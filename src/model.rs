use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};

/// Longest wait for the response headers and for each read of the body.
const STALL_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSize {
    Size0_8b,
    Size2b,
    Size8b,
    Size31b,
}

impl ModelSize {
    pub const ALL: [ModelSize; 4] = [
        ModelSize::Size0_8b,
        ModelSize::Size2b,
        ModelSize::Size8b,
        ModelSize::Size31b,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ModelSize::Size0_8b => "0.8b",
            ModelSize::Size2b => "2b",
            ModelSize::Size8b => "8b",
            ModelSize::Size31b => "31b",
        }
    }

    pub fn repository(self) -> String {
        format!("pfnet/plamo-3-translate-{}-GGUF", self.as_str())
    }

    pub fn file_name(self) -> String {
        format!("plamo-3-translate-{}-Q4_K_M.gguf", self.as_str())
    }

    pub fn url(self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/main/{}",
            self.repository(),
            self.file_name()
        )
    }
}

pub fn cache_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("PLAMO_TR_LOCAL_CACHE_DIR") {
        if path.is_empty() {
            bail!("PLAMO_TR_LOCAL_CACHE_DIR must not be empty");
        }
        return Ok(path.into());
    }
    let dir = dirs::cache_dir().context("could not determine the user cache directory")?;
    Ok(dir.join("plamo-tr-local"))
}

pub fn cached_path(size: ModelSize) -> Result<PathBuf> {
    Ok(cache_dir()?.join(size.file_name()))
}

/// Check that a path points to a readable, regular file with a GGUF header.
pub fn validate_gguf(path: &Path) -> Result<()> {
    let metadata = fs::metadata(path)
        .with_context(|| format!("cannot access model file {}", path.display()))?;
    if !metadata.is_file() {
        bail!("model path {} is not a regular file", path.display());
    }
    if metadata.len() < 24 {
        bail!(
            "model file {} is too short for a GGUF header",
            path.display()
        );
    }
    let mut magic = [0; 4];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .with_context(|| format!("failed to read model file {}", path.display()))?;
    if &magic != b"GGUF" {
        bail!("model file {} is not a GGUF file", path.display());
    }
    Ok(())
}

fn cache_entry_exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => {
            Err(error).with_context(|| format!("cannot access cache entry {}", path.display()))
        }
    }
}

fn check_cached(path: &Path) -> Result<()> {
    validate_gguf(path)
        .context("invalid cached model; move it out of the cache before downloading again")
}

/// Return a cached model without downloading it.
pub fn require_cached(size: ModelSize) -> Result<PathBuf> {
    let path = cached_path(size)?;
    if !cache_entry_exists(&path)? {
        bail!(
            "no cached model at {} (--offline); pass --model-file or download the model separately",
            path.display()
        );
    }
    check_cached(&path)?;
    Ok(path)
}

/// The path of the model file, downloaded into the cache on first use.
pub fn ensure(size: ModelSize) -> Result<PathBuf> {
    let path = cached_path(size)?;
    if cache_entry_exists(&path)? {
        check_cached(&path)?;
    } else {
        download(size, &path)?;
    }
    Ok(path)
}

struct PartialDownload(PathBuf);

impl PartialDownload {
    fn create(path: &Path) -> Result<(Self, File)> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let partial = path.with_extension(format!("gguf.part-{}-{number}", std::process::id()));
            match File::create_new(&partial) {
                Ok(file) => return Ok((Self(partial), file)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("failed to create {}", partial.display()));
                }
            }
        }
    }
}

impl Drop for PartialDownload {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn download(size: ModelSize, path: &Path) -> Result<()> {
    download_from(&size.url(), path, STALL_TIMEOUT)
}

fn download_from(url: &str, path: &Path, stall_timeout: Duration) -> Result<()> {
    let dir = path
        .parent()
        .context("the model path has no parent directory")?;
    std::fs::create_dir_all(dir)
        .with_context(|| format!("failed to create the cache directory {}", dir.display()))?;
    eprintln!("downloading {url}");
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(stall_timeout)
        .build()
        .context("failed to build the HTTP client")?;
    let mut response = client
        .get(url)
        .send()
        .with_context(|| format!("failed to download {url}"))?;
    if !response.status().is_success() {
        bail!("failed to download {url}: {}", response.status());
    }
    let total = response.content_length();
    let (partial, file) = PartialDownload::create(path)?;
    let mut file = BufWriter::new(file);
    let progress = std::io::stderr().is_terminal();
    let mut buffer = vec![0; 1 << 20];
    let mut written: u64 = 0;
    loop {
        let read = response
            .read(&mut buffer)
            .with_context(|| format!("failed to download {url}"))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .with_context(|| format!("failed to write {}", partial.0.display()))?;
        written += read as u64;
        if progress {
            match total {
                Some(total) => eprint!("\r{} / {} MB", written / 1_000_000, total / 1_000_000),
                None => eprint!("\r{} MB", written / 1_000_000),
            }
        }
    }
    if progress {
        eprintln!();
    }
    file.flush()
        .with_context(|| format!("failed to write {}", partial.0.display()))?;
    if let Some(total) = total
        && written != total
    {
        bail!("download of {url} ended after {written} of {total} bytes");
    }
    drop(file);
    validate_gguf(&partial.0).context("the downloaded file is not a usable GGUF file")?;
    fs::rename(&partial.0, path)
        .with_context(|| format!("failed to move the model to {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::{Shutdown, TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    const BODY: &[u8] = b"GGUF\x03\0\0\0 a small GGUF header";
    const PATIENT: Duration = Duration::from_secs(10);

    /// Serve one connection from a local port and return the outcome of the
    /// download, the files left in the cache, and the downloaded model.
    fn download_with(
        name: &str,
        stall_timeout: Duration,
        serve: impl FnOnce(TcpStream) + Send + 'static,
    ) -> (Result<()>, Vec<String>, Option<Vec<u8>>) {
        let dir =
            std::env::temp_dir().join(format!("plamo-download-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
        thread::spawn(move || {
            let mut stream = listener.accept().unwrap().0;
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            serve(stream);
        });
        let path = dir.join("model.gguf");
        let (sender, receiver) = mpsc::channel();
        let target = path.clone();
        thread::spawn(move || sender.send(download_from(&url, &target, stall_timeout)));
        let result = receiver.recv_timeout(Duration::from_secs(20));
        let files = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        let model = fs::read(&path).ok();
        fs::remove_dir_all(&dir).unwrap();
        (result.expect("the download hangs"), files, model)
    }

    fn head(status: &str, length: usize) -> Vec<u8> {
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n")
            .into_bytes()
    }

    /// Keep the connection open until the client closes it.
    fn stall(mut stream: TcpStream) {
        let _ = stream.read(&mut [0]);
    }

    fn assert_fails(outcome: (Result<()>, Vec<String>, Option<Vec<u8>>), message: &str) {
        let (result, files, _) = outcome;
        let error = format!("{:#}", result.unwrap_err());
        assert!(error.contains(message), "{error}");
        assert!(files.is_empty(), "left {files:?}");
    }

    #[test]
    fn download_fails_when_the_server_never_responds() {
        let outcome = download_with("silent", Duration::from_millis(300), stall);
        assert_fails(outcome, "timed out");
    }

    #[test]
    fn download_fails_when_the_body_stalls() {
        let outcome = download_with("stalled", Duration::from_millis(300), |mut stream| {
            stream.write_all(&head("200 OK", BODY.len())).unwrap();
            stream.write_all(&BODY[..8]).unwrap();
            stall(stream);
        });
        assert_fails(outcome, "timed out");
    }

    #[test]
    fn slow_download_may_take_longer_than_the_stall_timeout() {
        let stall_timeout = Duration::from_secs(1);
        let (result, files, model) = download_with("slow", stall_timeout, move |mut stream| {
            stream.set_nodelay(true).unwrap();
            stream.write_all(&head("200 OK", BODY.len())).unwrap();
            for chunk in BODY.chunks(BODY.len().div_ceil(10)) {
                thread::sleep(stall_timeout / 5);
                stream.write_all(chunk).unwrap();
            }
        });
        result.unwrap();
        assert_eq!(files, ["model.gguf"]);
        assert_eq!(model.as_deref(), Some(BODY));
    }

    #[test]
    fn download_reports_http_errors() {
        let outcome = download_with("status", PATIENT, |mut stream| {
            stream
                .write_all(&head("503 Service Unavailable", 0))
                .unwrap();
        });
        assert_fails(outcome, "503 Service Unavailable");
    }

    #[test]
    fn download_rejects_a_truncated_body() {
        let outcome = download_with("truncated", PATIENT, |mut stream| {
            stream.write_all(&head("200 OK", BODY.len() + 1)).unwrap();
            stream.write_all(BODY).unwrap();
            stream.shutdown(Shutdown::Write).unwrap();
        });
        assert_fails(outcome, "failed to download");
    }

    #[test]
    fn download_rejects_a_body_that_is_not_gguf() {
        let outcome = download_with("html", PATIENT, |mut stream| {
            let page = b"<!DOCTYPE html><title>Sign in</title>";
            stream.write_all(&head("200 OK", page.len())).unwrap();
            stream.write_all(page).unwrap();
        });
        assert_fails(outcome, "not a usable GGUF file");
    }

    #[test]
    fn download_reports_a_refused_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
        drop(listener);
        let dir =
            std::env::temp_dir().join(format!("plamo-download-{}-refused", std::process::id()));
        let result = download_from(&url, &dir.join("model.gguf"), PATIENT);
        let files = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(format!("{:#}", result.unwrap_err()).contains("failed to download"));
        assert_eq!(files, 0);
    }

    #[test]
    fn urls_point_at_the_q4_k_m_gguf() {
        assert_eq!(
            ModelSize::Size2b.url(),
            "https://huggingface.co/pfnet/plamo-3-translate-2b-GGUF/resolve/main/plamo-3-translate-2b-Q4_K_M.gguf"
        );
        assert_eq!(
            ModelSize::Size0_8b.file_name(),
            "plamo-3-translate-0.8b-Q4_K_M.gguf"
        );
    }
}
