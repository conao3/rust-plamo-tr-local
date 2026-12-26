use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

struct Fixtures(PathBuf);

impl Fixtures {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("translate-cli-{}-{number}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixtures: {error}"),
            }
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plamo-tr-local"));
        command
            .env("PLAMO_TR_LOCAL_CACHE_DIR", self.0.join("cache"))
            .env_remove("PLAMO_TR_LOCAL_MODEL_FILE")
            .env_remove("PLAMO_TR_LOCAL_GPU_LAYERS");
        command
    }

    fn run(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = self
            .command()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        {
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(input).unwrap();
        }
        child.wait_with_output().unwrap()
    }
}

impl Drop for Fixtures {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn status(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn json_lines(output: &Output) -> Vec<Value> {
    std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn single_dry_run_reads_file_and_only_reports_canonical_direction() {
    let fixtures = Fixtures::new();
    let path = fixtures.0.join("article.txt");
    fs::write(&path, "  A short article.\r\n").unwrap();
    let output = fixtures.run(
        &[
            "text",
            "translate-text",
            "--text",
            &format!("file://{}", path.display()),
            "--source-language-code",
            " EN ",
            "--target-language-code",
            "zh-hANS",
            "--model-file",
            "missing.gguf",
            "--dry-run",
        ],
        b"",
    );
    status(&output, 0);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        value,
        json!({"SourceLanguageCode": "en", "TargetLanguageCode": "zh-Hans"})
    );
    assert!(!fixtures.0.join("cache").exists());
}

#[test]
fn invalid_user_inputs_fail_before_model_lookup() {
    let fixtures = Fixtures::new();
    for (extra, input, expected, diagnostic) in [
        (
            &[][..],
            b"  \n".as_slice(),
            252,
            "the text to translate is empty",
        ),
        (
            &["--context", "<|plamo:tag|>"],
            b"Hello",
            254,
            "must not contain",
        ),
        (
            &[
                "--source-language-code",
                "fr",
                "--target-language-code",
                "ko",
            ],
            b"Bonjour",
            254,
            "not supported",
        ),
        (
            &["--target-language-code", "en", "--writing-style", "plain"],
            b"Hello",
            252,
            "needs --target-language-code ja",
        ),
    ] {
        let mut args = vec!["text", "translate-text", "--offline"];
        args.extend(extra);
        let output = fixtures.run(&args, input);
        status(&output, expected);
        assert!(String::from_utf8_lossy(&output.stderr).contains(diagnostic));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn batch_dry_run_preserves_ids_and_continues_past_input_errors() {
    let fixtures = Fixtures::new();
    let output = fixtures.run(
        &["text", "batch-translate-text", "--source-language-code", "en", "--dry-run"],
        b"{\"Id\":{\"row\":1},\"Text\":\"A sample\"}\n\n{\"Id\":2,\"Text\":\" \"}\n{\"Id\":3,\"Text\":\"Another sample\"}\n",
    );
    status(&output, 0);
    assert_eq!(
        json_lines(&output),
        [
            json!({"Id": {"row": 1}, "SourceLanguageCode": "en", "TargetLanguageCode": "ja"}),
            json!({"Id": 2, "Error": "the text to translate is empty"}),
            json!({"Id": 3, "SourceLanguageCode": "en", "TargetLanguageCode": "ja"}),
        ]
    );
    assert!(!fixtures.0.join("cache").exists());
}

#[test]
fn debug_prints_the_parameters_once_without_the_input() {
    let fixtures = Fixtures::new();
    for (command, input) in [
        ("translate-text", "secret text"),
        (
            "batch-translate-text",
            "{\"Id\":\"secret id\",\"Text\":\"secret text\",\"Context\":\"secret context\"}\n{\"Text\":\"secret text\"}\n",
        ),
    ] {
        let mut args = vec!["text", command, "--source-language-code", "en"];
        args.extend(["--model-size", "8b", "--dry-run"]);
        args.extend(["--glossary", "Source=secret term,Target=secret word"]);
        let quiet = fixtures.run(&args, input.as_bytes());
        status(&quiet, 0);
        assert!(quiet.stderr.is_empty());
        args.push("--debug");
        let output = fixtures.run(&args, input.as_bytes());
        status(&output, 0);
        assert_eq!(output.stdout, quiet.stdout);
        let stderr = String::from_utf8(output.stderr).unwrap();
        let parameters = stderr.strip_prefix("parameters: ").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(parameters).unwrap(),
            json!({
                "SourceLanguageCode": "en",
                "TargetLanguageCode": null,
                "WritingStyle": null,
                "ModelSize": "8b",
                "ModelFile": null,
                "GpuLayers": null,
            })
        );
    }
}

#[test]
fn batch_reports_a_malformed_line_without_loading_a_model_for_invalid_input() {
    let fixtures = Fixtures::new();
    let output = fixtures.run(
        &["text", "batch-translate-text", "--offline"],
        b"{\"Id\":4,\"Text\":\"   \"}\r\n\r\n{invalid}\r\n",
    );
    status(&output, 252);
    assert_eq!(
        json_lines(&output),
        [json!({"Id": 4, "Error": "the text to translate is empty"})]
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("line 3:"));
    assert!(!fixtures.0.join("cache").exists());
}

#[test]
fn offline_and_bad_local_models_give_actionable_errors() {
    let fixtures = Fixtures::new();
    let output = fixtures.run(
        &["text", "translate-text", "--text", "Hello", "--offline"],
        b"",
    );
    status(&output, 255);
    assert!(String::from_utf8_lossy(&output.stderr).contains("no cached model"));
    assert!(!fixtures.0.join("cache").exists());

    let output = fixtures.run(
        &[
            "text",
            "translate-text",
            "--text",
            "Hello",
            "--model-file",
            fixtures.0.to_str().unwrap(),
        ],
        b"",
    );
    status(&output, 255);
    assert!(String::from_utf8_lossy(&output.stderr).contains("not a regular file"));
}

#[test]
fn list_models_distinguishes_headers_from_invalid_cache_entries() {
    let fixtures = Fixtures::new();
    let cache = fixtures.0.join("cache");
    fs::create_dir(&cache).unwrap();
    fs::create_dir(cache.join("plamo-3-translate-0.8b-Q4_K_M.gguf")).unwrap();
    fs::write(cache.join("plamo-3-translate-2b-Q4_K_M.gguf"), b"GGUF").unwrap();
    let mut header = [0; 24];
    header[..4].copy_from_slice(b"GGUF");
    header[4] = 3;
    fs::write(cache.join("plamo-3-translate-8b-Q4_K_M.gguf"), header).unwrap();
    fs::write(cache.join("plamo-3-translate-31b-Q4_K_M.gguf"), [0; 24]).unwrap();
    let output = fixtures.run(&["model", "list-models"], b"");
    status(&output, 0);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let downloaded: Vec<_> = value["Models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|model| model["Downloaded"].as_bool().unwrap())
        .collect();
    assert_eq!(downloaded, [false, false, true, false]);
}

#[test]
fn language_output_is_available_in_all_formats() {
    let fixtures = Fixtures::new();
    for (format, expected) in [
        ("json", "\"LanguageCode\": \"ja\""),
        ("text", "ja\tJapanese"),
        ("table", "| ja"),
    ] {
        let output = fixtures.run(&["language", "list-languages", "--output", format], b"");
        status(&output, 0);
        assert!(String::from_utf8_lossy(&output.stdout).contains(expected));
    }
}
