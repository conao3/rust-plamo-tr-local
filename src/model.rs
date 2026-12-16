use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};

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
    let dir = path
        .parent()
        .context("the model path has no parent directory")?;
    std::fs::create_dir_all(dir)
        .with_context(|| format!("failed to create the cache directory {}", dir.display()))?;
    let url = size.url();
    eprintln!("downloading {url}");
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(None)
        .build()
        .context("failed to build the HTTP client")?;
    let mut response = client
        .get(&url)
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
    use super::*;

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
