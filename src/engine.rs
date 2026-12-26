use std::num::NonZeroU32;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::{LogOptions, send_logs_to_tracing};

use crate::lang::Direction;

const RESERVED: &str = "<|plamo:";
const STOP_TOKENS: &[&str] = &["<|plamo:tag|>", "<|plamo:bos|>"];
const CHUNK_TOKENS: usize = 4096;

/// The model cannot translate the input (too long, or it contains PFML tokens).
#[derive(Debug)]
pub struct InputError(pub String);

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InputError {}

pub struct Term {
    pub source: String,
    pub target: String,
}

pub struct Options<'a> {
    pub direction: &'a Direction,
    pub writing_style: Option<&'a str>,
    pub context: Option<&'a str>,
    pub glossary: &'a [Term],
}

/// Build the PFML3 prompt of one translation, without the leading BOS token.
pub fn prompt(text: &str, options: &Options) -> String {
    let mut prompt = String::from("<|plamo:tag|>dataset<|plamo:msg|>translation");
    if let Some(context) = options.context.filter(|context| !context.is_empty()) {
        prompt.push_str("<|plamo:tag|>context<|plamo:msg|>");
        prompt.push_str(context);
    }
    if !options.glossary.is_empty() {
        prompt.push_str("<|plamo:tag|>glossary");
        for term in options.glossary {
            prompt.push_str("<|plamo:index|>");
            prompt.push_str(&term.source);
            prompt.push_str("<|plamo:item|>");
            prompt.push_str(&term.target);
        }
    }
    prompt.push_str("<|plamo:tag|>input");
    if let Some(source) = options.direction.source {
        prompt.push_str("<|plamo:key|>lang<|plamo:val|>");
        prompt.push_str(&source.to_ascii_lowercase());
    }
    prompt.push_str("<|plamo:msg|>");
    prompt.push_str(text);
    prompt.push_str("<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>");
    prompt.push_str(&options.direction.target.to_ascii_lowercase());
    if let Some(form) = options.writing_style {
        prompt.push_str("<|plamo:key|>form<|plamo:val|>");
        prompt.push_str(form);
    }
    prompt.push_str("<|plamo:msg|>");
    prompt
}

/// Check prompt fields without loading a model. Token limits are checked during translation.
pub fn validate_input(text: &str, options: &Options) -> Result<()> {
    if text.trim().is_empty() {
        return Err(InputError("the text to translate is empty".into()).into());
    }
    let fields = [Some(text), options.context].into_iter().flatten().chain(
        options
            .glossary
            .iter()
            .flat_map(|term| [term.source.as_str(), term.target.as_str()]),
    );
    for field in fields {
        if field.contains(RESERVED) {
            return Err(InputError(format!("the input must not contain `{RESERVED}`")).into());
        }
    }
    if options
        .glossary
        .iter()
        .any(|term| term.source.trim().is_empty() || term.target.trim().is_empty())
    {
        return Err(InputError("glossary sources and targets must not be empty".into()).into());
    }
    if let Some(style) = options.writing_style {
        if options.direction.target != "ja" {
            return Err(InputError("--writing-style needs the target language ja".into()).into());
        }
        if !matches!(style, "plain" | "polite") {
            return Err(InputError("writing style must be plain or polite".into()).into());
        }
    }
    Ok(())
}

/// Split after blank lines, including lines with spaces and CRLF.
fn paragraphs(text: &str) -> impl Iterator<Item = &str> {
    let mut end = 0;
    let mut start = 0;
    text.split_inclusive('\n').filter_map(move |line| {
        end += line.len();
        if line.trim().is_empty() || end == text.len() {
            let paragraph = &text[start..end];
            start = end;
            Some(paragraph)
        } else {
            None
        }
    })
}

/// Group adjacent slices under the limit without dropping their separators.
fn group<'a>(
    text: &'a str,
    units: impl Iterator<Item = &'a str>,
    limit: usize,
    count: &impl Fn(&str) -> usize,
) -> Vec<&'a str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut end = 0;
    // Trailing whitespace is trimmed before counting, so it cannot push a group over the limit.
    let mut fits = false;
    for unit in units {
        let next = end + unit.len();
        if start != end && !(fits && unit.trim().is_empty()) {
            fits = count(text[start..next].trim()) <= limit;
            if !fits {
                pieces.push(&text[start..end]);
                start = end;
            }
        }
        end = next;
    }
    if start != end {
        pieces.push(&text[start..end]);
    }
    pieces
}

/// Prefer whole paragraphs; fall back to whole lines for oversized paragraphs.
fn split(text: &str, limit: usize, count: impl Fn(&str) -> usize) -> Result<Vec<&str>> {
    let mut pieces = Vec::new();
    for paragraph in group(text, paragraphs(text), limit, &count) {
        if count(paragraph.trim()) <= limit {
            pieces.push(paragraph);
            continue;
        }
        for lines in group(paragraph, paragraph.split_inclusive('\n'), limit, &count) {
            if count(lines.trim()) > limit {
                bail!(InputError(format!(
                    "a line is longer than the {limit}-token chunk limit"
                )));
            }
            pieces.push(lines);
        }
    }
    Ok(pieces)
}

fn translate_pieces(
    pieces: Vec<&str>,
    mut translate: impl FnMut(&str) -> Result<String>,
) -> Result<String> {
    let mut output = String::new();
    for piece in pieces {
        let body = piece.trim();
        if body.is_empty() {
            output.push_str(piece);
            continue;
        }
        let leading = piece.len() - piece.trim_start().len();
        output.push_str(&piece[..leading]);
        output.push_str(&translate(body)?);
        output.push_str(&piece[leading + body.len()..]);
    }
    Ok(output)
}

pub struct Translator {
    backend: LlamaBackend,
    model: LlamaModel,
    stop: Vec<LlamaToken>,
    threads: i32,
    logs: bool,
}

impl Translator {
    pub fn load(path: &Path, gpu_layers: Option<u32>, logs: bool) -> Result<Self> {
        if logs {
            let _ = tracing_subscriber::fmt()
                .with_writer(std::io::stderr)
                .try_init();
        }
        send_logs_to_tracing(LogOptions::default().with_logs_enabled(logs));
        let backend = LlamaBackend::init().context("failed to start llama.cpp")?;
        let started = Instant::now();
        let params = LlamaModelParams::default().with_n_gpu_layers(gpu_layers.unwrap_or(u32::MAX));
        let model = LlamaModel::load_from_file(&backend, path, &params)
            .with_context(|| format!("failed to load the model {}", path.display()))?;
        if logs {
            eprintln!("model: loaded in {} ms", started.elapsed().as_millis());
        }
        let mut stop = Vec::new();
        for marker in STOP_TOKENS {
            let tokens = model.vocab().tokenize(marker.as_bytes(), false, true);
            let [token] = tokens.as_slice() else {
                bail!(
                    "{} does not have the PLaMo 3 Translate tokenizer (missing {marker})",
                    path.display()
                );
            };
            stop.push(*token);
        }
        let threads = std::env::var("PLAMO_TR_LOCAL_THREADS")
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .filter(|&threads| threads > 0)
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map_or(4, |n| (n.get() * 3 / 4).max(1))
                    .try_into()
                    .unwrap_or(4)
            });
        Ok(Translator {
            backend,
            model,
            stop,
            threads,
            logs,
        })
    }

    fn tokenize(&self, text: &str) -> Vec<LlamaToken> {
        self.model.vocab().tokenize(text.as_bytes(), true, true)
    }

    /// Translate `text`. A long text is translated a few paragraphs at a time.
    pub fn translate(&self, text: &str, options: &Options) -> Result<String> {
        validate_input(text, options)?;
        let capacity = self.model.n_ctx_train() as usize;
        let overhead = self.tokenize(&prompt("", options)).len();
        let limit = CHUNK_TOKENS.min(capacity.saturating_sub(overhead + 16));
        if limit == 0 {
            bail!(InputError(format!(
                "the prompt leaves no room for text in the model's {capacity}-token context; shorten the context or glossary"
            )));
        }
        let pieces = split(text, limit, |piece| self.tokenize(piece).len())?;
        translate_pieces(pieces, |piece| self.generate(&prompt(piece, options)))
    }

    fn generate(&self, prompt: &str) -> Result<String> {
        let tokens = self.tokenize(prompt);
        let limit = self.model.n_ctx_train() as usize;
        let max_output = (tokens.len() * 3 + 256).min(limit.saturating_sub(tokens.len()));
        if max_output < 16 {
            bail!(InputError(format!(
                "the text does not fit in the {limit} tokens of the model"
            )));
        }
        let n_ctx = tokens.len() + max_output;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n_ctx as u32))
            .with_n_batch(n_ctx as u32)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut context = self
            .model
            .new_context(&self.backend, params)
            .context("failed to create the llama.cpp context")?;
        let started = Instant::now();
        let mut batch = LlamaBatch::new(n_ctx, 1);
        batch.add_sequence(&tokens, 0, false)?;
        context
            .decode(&mut batch)
            .context("failed to read the prompt")?;
        let read = started.elapsed();
        let mut sampler = LlamaSampler::greedy();
        let vocab = self.model.vocab();
        let mut output = Vec::new();
        let mut generated = 0;
        let mut first = None;
        for offset in 0..=max_output {
            let token = sampler.sample(&context, batch.n_tokens() - 1);
            sampler.accept(token);
            first.get_or_insert_with(|| started.elapsed());
            if vocab.is_eog(token) || self.stop.contains(&token) {
                break;
            }
            if offset == max_output {
                bail!(InputError(format!(
                    "translation did not finish within {max_output} output tokens"
                )));
            }
            generated += 1;
            output.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, (tokens.len() + offset) as i32, &[0], true)?;
            context.decode(&mut batch).context("failed to generate")?;
        }
        if self.logs {
            eprintln!(
                "prompt: {} tokens in {} ms, first token in {} ms, output: {generated} tokens in {} ms, threads: {}",
                tokens.len(),
                read.as_millis(),
                first.unwrap_or(read).as_millis(),
                (started.elapsed() - read).as_millis(),
                self.threads
            );
        }
        Ok(String::from_utf8_lossy(&output).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn direction(source: Option<&'static str>, target: &'static str) -> Direction {
        Direction { source, target }
    }

    #[test]
    fn prompt_follows_the_pfml3_template() {
        let direction = direction(Some("en"), "zh-Hans");
        let options = Options {
            direction: &direction,
            writing_style: None,
            context: None,
            glossary: &[],
        };
        assert_eq!(
            prompt("Hello", &options),
            "<|plamo:tag|>dataset<|plamo:msg|>translation<|plamo:tag|>input<|plamo:key|>lang<|plamo:val|>en<|plamo:msg|>Hello<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>zh-hans<|plamo:msg|>"
        );
    }

    #[test]
    fn prompt_carries_context_glossary_and_form() {
        let direction = direction(None, "ja");
        let glossary = [Term {
            source: "owner".into(),
            target: "担当者".into(),
        }];
        let options = Options {
            direction: &direction,
            writing_style: Some("polite"),
            context: Some("A task list"),
            glossary: &glossary,
        };
        assert_eq!(
            prompt("Filter by owner.", &options),
            "<|plamo:tag|>dataset<|plamo:msg|>translation<|plamo:tag|>context<|plamo:msg|>A task list<|plamo:tag|>glossary<|plamo:index|>owner<|plamo:item|>担当者<|plamo:tag|>input<|plamo:msg|>Filter by owner.<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>ja<|plamo:key|>form<|plamo:val|>polite<|plamo:msg|>"
        );
    }

    #[test]
    fn rejects_reserved_tokens_and_style_outside_japanese() {
        let to_ja = direction(None, "ja");
        let to_en = direction(None, "en");
        let options = |direction, writing_style| Options {
            direction,
            writing_style,
            context: None,
            glossary: &[],
        };
        assert!(validate_input("a <|plamo:tag|> b", &options(&to_ja, None)).is_err());
        assert!(validate_input("Hello", &options(&to_en, Some("plain"))).is_err());
        assert!(validate_input("Hello", &options(&to_ja, Some("plain"))).is_ok());
    }

    #[test]
    fn rejects_empty_text() {
        let to_ja = direction(None, "ja");
        let options = Options {
            direction: &to_ja,
            writing_style: None,
            context: None,
            glossary: &[],
        };
        for text in ["", "   \n\t "] {
            let error = validate_input(text, &options).unwrap_err();
            assert!(
                error.downcast_ref::<InputError>().is_some(),
                "expected InputError, got: {error:#}"
            );
        }
    }

    #[test]
    fn splits_at_paragraphs_then_lines() {
        let count = |text: &str| text.len();
        let split_text = |text, limit| split(text, limit, count).unwrap();
        assert_eq!(split_text("aa\n\nbb", 10), vec!["aa\n\nbb"]);
        assert_eq!(split_text("aaaa\n\nbbbb", 5), vec!["aaaa\n\n", "bbbb"]);
        assert_eq!(
            split_text("aaa\nbbb\n\ncc", 5),
            vec!["aaa\n", "bbb\n\n", "cc"]
        );
        assert!(split("aaaaaa", 5, count).is_err());
    }

    #[test]
    fn blank_lines_do_not_recount_a_group_that_fits() {
        let text = format!("a\n{}b", "\n".repeat(100));
        let calls = std::cell::Cell::new(0);
        let count = |piece: &str| {
            calls.set(calls.get() + 1);
            piece.len()
        };
        let pieces = group(&text, paragraphs(&text), 50, &count);
        assert_eq!(pieces, [&text[..text.len() - 1], "b"]);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn chunks_keep_whitespace_without_sending_it_to_the_model() {
        let text = " \r\n\tαβ\r\n \t\r\n\r\n  γδ\r\n  ";
        let pieces = split(text, 5, str::len).unwrap();
        assert_eq!(pieces.concat(), text);
        let mut bodies = Vec::new();
        let translated = translate_pieces(pieces, |piece| {
            bodies.push(piece.to_owned());
            Ok("text".into())
        })
        .unwrap();
        assert_eq!(bodies, ["αβ", "γδ"]);
        assert_eq!(translated, " \r\n\ttext\r\n \t\r\n\r\n  text\r\n  ");
    }
}
