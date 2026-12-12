//! Copperwick's on-device language model.
//!
//! - [`MODELS`]: Qwen3 GGUF files (Apache-2.0), pinned to a Hugging Face revision with their
//!   SHA-256. [`recommended`] picks one for the machine's memory.
//! - [`download`]: resumable download with progress, SHA-256 verified before the file is used.
//! - [`Engine`]: llama.cpp with the GPU where it helps (Metal on Apple silicon; Vulkan through a
//!   loadable backend on Windows and Linux) and the CPU otherwise, generating text constrained
//!   by a grammar.
//!
//! The model is only ever asked to fill in a query plan; it has no access to the database.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

fn hex_sha256(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub params: &'static str,
    pub file: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub sha256: &'static str,
    pub size: u64,
    /// The least total memory (GiB) to offer this one.
    pub min_ram_gib: u64,
    /// Picked automatically when memory allows (the 4B model is offered, never picked: in our
    /// evaluation it was slower and no more accurate than 1.7B at writing query plans).
    pub auto: bool,
    pub license: &'static str,
}

impl ModelSpec {
    pub fn url(&self) -> String {
        format!("https://huggingface.co/{}/resolve/{}/{}", self.repo, self.revision, self.file)
    }
    pub fn size_label(&self) -> String {
        format!("{:.1} GB", self.size as f64 / 1_000_000_000.0)
    }
}

pub const MODELS: [ModelSpec; 3] = [
    ModelSpec {
        id: "qwen3-0.6b-q8",
        name: "Qwen3 0.6B (Q8_0)",
        params: "0.6B",
        file: "Qwen3-0.6B-Q8_0.gguf",
        repo: "Qwen/Qwen3-0.6B-GGUF",
        revision: "23749fefcc72300e3a2ad315e1317431b06b590a",
        sha256: "9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031",
        size: 639_446_688,
        min_ram_gib: 0,
        auto: true,
        license: "Apache-2.0",
    },
    ModelSpec {
        id: "qwen3-1.7b-q8",
        name: "Qwen3 1.7B (Q8_0)",
        params: "1.7B",
        file: "Qwen3-1.7B-Q8_0.gguf",
        repo: "Qwen/Qwen3-1.7B-GGUF",
        revision: "90862c4b9d2787eaed51d12237eafdfe7c5f6077",
        sha256: "061b54daade076b5d3362dac252678d17da8c68f07560be70818cace6590cb1a",
        size: 1_834_426_016,
        min_ram_gib: 8,
        auto: true,
        license: "Apache-2.0",
    },
    ModelSpec {
        id: "qwen3-4b-q4km",
        name: "Qwen3 4B (Q4_K_M)",
        params: "4B",
        file: "Qwen3-4B-Q4_K_M.gguf",
        repo: "Qwen/Qwen3-4B-GGUF",
        revision: "bc640142c66e1fdd12af0bd68f40445458f3869b",
        sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        size: 2_497_280_256,
        min_ram_gib: 16,
        auto: false,
        license: "Apache-2.0",
    },
];

pub fn spec(id: &str) -> Option<&'static ModelSpec> {
    MODELS.iter().find(|m| m.id == id)
}

/// Total physical memory in bytes (cached for the lifetime of the process).
pub fn total_ram() -> u64 {
    static RAM: OnceLock<u64> = OnceLock::new();
    *RAM.get_or_init(|| match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            sys.total_memory()
        }
        Err(_) => 0,
    })
}

fn ram_gib(ram_bytes: u64) -> u64 {
    let gib = ram_bytes / (1024 * 1024 * 1024);
    // 7.8 GiB machines report as 7; treat "8 GB" machines as 8.
    if ram_bytes % (1024 * 1024 * 1024) > 700 * 1024 * 1024 { gib + 1 } else { gib }
}

/// The model to download by default: the largest automatic one the machine's memory holds.
pub fn recommended(ram_bytes: u64) -> &'static ModelSpec {
    let gib = ram_gib(ram_bytes);
    MODELS.iter().rev().find(|m| m.auto && gib >= m.min_ram_gib).unwrap_or(&MODELS[0])
}

/// Every model this machine can run, smallest first.
pub fn available(ram_bytes: u64) -> Vec<&'static ModelSpec> {
    let gib = ram_gib(ram_bytes);
    MODELS.iter().filter(|m| gib >= m.min_ram_gib).collect()
}

pub fn model_path(dir: &Path, spec: &ModelSpec) -> PathBuf {
    dir.join(spec.file)
}

fn verified_marker(dir: &Path, spec: &ModelSpec) -> PathBuf {
    dir.join(format!("{}.verified", spec.file))
}

/// Present and verified (the checksum was checked when it finished downloading or importing).
pub fn is_installed(dir: &Path, spec: &ModelSpec) -> bool {
    let path = model_path(dir, spec);
    let size_ok = std::fs::metadata(&path).map(|m| m.len() == spec.size).unwrap_or(false);
    let marker_ok =
        std::fs::read_to_string(verified_marker(dir, spec)).map(|s| s.trim() == spec.sha256).unwrap_or(false);
    size_ok && marker_ok
}

pub fn installed(dir: &Path) -> Vec<&'static ModelSpec> {
    MODELS.iter().filter(|m| is_installed(dir, m)).collect()
}

pub fn remove(dir: &Path, spec: &ModelSpec) {
    let _ = std::fs::remove_file(model_path(dir, spec));
    let _ = std::fs::remove_file(verified_marker(dir, spec));
    let _ = std::fs::remove_file(part_path(dir, spec));
}

fn part_path(dir: &Path, spec: &ModelSpec) -> PathBuf {
    dir.join(format!("{}.part", spec.file))
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("No internet connection, or Hugging Face couldn't be reached: {0}")]
    Network(String),
    #[error("The download was cancelled.")]
    Cancelled,
    #[error("The downloaded file didn't match its checksum, so it was deleted. Try again.")]
    Checksum,
    #[error("Couldn't save the model: {0}")]
    Io(String),
    #[error("Not enough free disk space: the model needs {0}.")]
    NoSpace(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    /// Bytes per second over the last update interval.
    pub rate: f64,
    pub verifying: bool,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.done as f64 / self.total as f64) as f32 }
    }
}

fn sha256_file_cancellable(path: &Path, mut on_progress: impl FnMut(u64) -> bool) -> std::io::Result<Option<String>> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        done += n as u64;
        if !on_progress(done) {
            return Ok(None);
        }
    }
    Ok(Some(hex_sha256(&h.finalize())))
}

/// SHA-256 of a file, hex.
pub fn sha256_file(path: &Path, mut on_progress: impl FnMut(u64)) -> std::io::Result<String> {
    sha256_file_cancellable(path, |done| {
        on_progress(done);
        true
    })
    .map(|opt| opt.expect("unconditional sha256_file never cancels"))
}

/// Use a model file the person already has (an air-gapped machine): copied in only if its
/// SHA-256 matches one of [`MODELS`].
pub fn import_file(src: &Path, dir: &Path) -> Result<&'static ModelSpec, DownloadError> {
    let size = std::fs::metadata(src).map_err(|e| DownloadError::Io(e.to_string()))?.len();
    let Some(spec) = MODELS.iter().find(|m| m.size == size) else { return Err(DownloadError::Checksum) };
    let sum = sha256_file(src, |_| {}).map_err(|e| DownloadError::Io(e.to_string()))?;
    if sum != spec.sha256 {
        return Err(DownloadError::Checksum);
    }
    std::fs::create_dir_all(dir).map_err(|e| DownloadError::Io(e.to_string()))?;
    let dst = model_path(dir, spec);
    let tmp = dir.join(format!("{}.importing", spec.file));
    if let Err(e) = std::fs::copy(src, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(DownloadError::Io(e.to_string()));
    }
    if let Err(e) = std::fs::rename(&tmp, &dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(DownloadError::Io(e.to_string()));
    }
    std::fs::write(verified_marker(dir, spec), spec.sha256).map_err(|e| DownloadError::Io(e.to_string()))?;
    Ok(spec)
}

/// Download `spec` into `dir`, resuming a partial download, calling `progress` about ten times a
/// second; return `false` from it to cancel (the partial file is kept for resuming).
pub fn download(
    spec: &ModelSpec,
    dir: &Path,
    mut progress: impl FnMut(Progress) -> bool,
) -> Result<PathBuf, DownloadError> {
    download_from(&spec.url(), spec, dir, &mut progress)
}

pub fn download_from(
    url: &str,
    spec: &ModelSpec,
    dir: &Path,
    progress: &mut dyn FnMut(Progress) -> bool,
) -> Result<PathBuf, DownloadError> {
    std::fs::create_dir_all(dir).map_err(|e| DownloadError::Io(e.to_string()))?;
    let part = part_path(dir, spec);
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > spec.size {
        let _ = std::fs::remove_file(&part);
        have = 0;
    }
    let remaining = spec.size.saturating_sub(have);
    if let Some(free) = free_space(dir)
        && free < remaining.saturating_add(200_000_000)
    {
        return Err(DownloadError::NoSpace(spec.size_label()));
    }
    if have < spec.size {
        let agent = ureq::Agent::new_with_config(
            ureq::config::Config::builder()
                .user_agent("Copperwick model downloader")
                .timeout_connect(Some(std::time::Duration::from_secs(20)))
                .build(),
        );
        let mut req = agent.get(url);
        if have > 0 {
            req = req.header("Range", &format!("bytes={have}-"));
        }
        let resp = req.call().map_err(|e| DownloadError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let resuming = status == 206;
        if !resuming {
            have = 0;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resuming)
            .truncate(!resuming)
            .open(&part)
            .map_err(|e| DownloadError::Io(e.to_string()))?;
        let mut reader = resp.into_body().into_reader();
        let mut buf = vec![0u8; 256 * 1024];
        let mut last = std::time::Instant::now();
        let mut last_done = have;
        loop {
            let n = reader.read(&mut buf).map_err(|e| DownloadError::Network(e.to_string()))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|e| DownloadError::Io(e.to_string()))?;
            have += n as u64;
            let elapsed = last.elapsed();
            if elapsed.as_millis() >= 100 {
                let rate = (have - last_done) as f64 / elapsed.as_secs_f64().max(1e-6);
                last = std::time::Instant::now();
                last_done = have;
                if !progress(Progress { done: have, total: spec.size, rate, verifying: false }) {
                    file.flush().ok();
                    return Err(DownloadError::Cancelled);
                }
            }
        }
        file.flush().map_err(|e| DownloadError::Io(e.to_string()))?;
    }
    // Verify the whole file before trusting it, aborting immediately if cancelled.
    let total = spec.size;
    let sum =
        match sha256_file_cancellable(&part, |done| progress(Progress { done, total, rate: 0.0, verifying: true }))
            .map_err(|e| DownloadError::Io(e.to_string()))?
        {
            Some(sum) => sum,
            None => return Err(DownloadError::Cancelled),
        };
    if sum != spec.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(DownloadError::Checksum);
    }
    let dst = model_path(dir, spec);
    std::fs::rename(&part, &dst).map_err(|e| DownloadError::Io(e.to_string()))?;
    std::fs::write(verified_marker(dir, spec), spec.sha256).map_err(|e| DownloadError::Io(e.to_string()))?;
    Ok(dst)
}

fn free_space(dir: &Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let canon = dir.canonicalize().ok()?;
    disks
        .iter()
        .filter(|d| canon.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

mod engine;
pub use engine::{Engine, EngineError, GpuChoice};

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn picks_by_memory() {
        assert_eq!(recommended(4 * GIB).id, "qwen3-0.6b-q8");
        assert_eq!(recommended(8 * GIB - 200 * 1024 * 1024).id, "qwen3-1.7b-q8");
        assert_eq!(recommended(8 * GIB).id, "qwen3-1.7b-q8");
        assert_eq!(recommended(16 * GIB).id, "qwen3-1.7b-q8");
        assert_eq!(recommended(128 * GIB).id, "qwen3-1.7b-q8");
        assert_eq!(available(16 * GIB).len(), 3);
        assert_eq!(available(4 * GIB).len(), 1);
        assert!(total_ram() > GIB);
    }

    #[test]
    fn urls_are_pinned_to_a_revision() {
        for m in &MODELS {
            assert!(m.url().contains(m.revision));
            assert_eq!(m.sha256.len(), 64);
            assert_eq!(m.license, "Apache-2.0");
        }
    }

    #[test]
    fn imports_only_files_with_the_right_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("fake.gguf");
        std::fs::write(&src, vec![0u8; 1000]).unwrap();
        assert!(matches!(import_file(&src, &dir.path().join("models")), Err(DownloadError::Checksum)));
    }

    /// A local HTTP server: the downloader resumes and rejects bad checksums.
    #[test]
    fn download_resumes_and_verifies() {
        use std::net::TcpListener;
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let sum: String = Sha256::digest(&body).iter().map(|b| format!("{b:02x}")).collect();
        let sum: &'static str = Box::leak(sum.into_boxed_str());
        let spec = ModelSpec { sha256: sum, size: body.len() as u64, file: "test.gguf", ..MODELS[0] };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let served = body.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(4) {
                let mut s = stream.unwrap();
                let mut req = [0u8; 4096];
                let n = s.read(&mut req).unwrap();
                let text = String::from_utf8_lossy(&req[..n]).to_lowercase();
                let start: usize = text
                    .lines()
                    .find_map(|l| l.strip_prefix("range: bytes="))
                    .and_then(|r| {
                        r.trim_end_matches('-')
                            .trim_end_matches("-\r")
                            .split('-')
                            .next()
                            .and_then(|x| x.trim().parse().ok())
                    })
                    .unwrap_or(0);
                let chunk = &served[start..];
                let head = if start > 0 {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\n\r\n",
                        chunk.len(),
                        start,
                        served.len() - 1,
                        served.len()
                    )
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", chunk.len())
                };
                s.write_all(head.as_bytes()).unwrap();
                s.write_all(chunk).unwrap();
            }
        });
        let dir = tempfile::tempdir().unwrap();
        // A partial file from an earlier attempt.
        std::fs::write(part_path(dir.path(), &spec), &body[..50_000]).unwrap();
        let url = format!("http://{addr}/test.gguf");
        let mut calls = 0;
        let path = download_from(&url, &spec, dir.path(), &mut |_| {
            calls += 1;
            true
        })
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert!(is_installed(dir.path(), &spec));
        assert!(calls > 0);

        // A corrupted partial file (wrong bytes) fails the checksum and is removed.
        let bad = ModelSpec { file: "bad.gguf", ..spec };
        let mut corrupt = body[..50_000].to_vec();
        corrupt[10] ^= 0xff;
        std::fs::write(part_path(dir.path(), &bad), corrupt).unwrap();
        assert!(matches!(download_from(&url, &bad, dir.path(), &mut |_| true), Err(DownloadError::Checksum)));
        assert!(!part_path(dir.path(), &bad).exists());
    }

    #[test]
    fn sha256_cancel_stops_on_first_chunk() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("big.bin");
        std::fs::write(&p, vec![7u8; (2 << 20) + 123]).unwrap();
        let mut chunks = 0usize;
        let res = sha256_file_cancellable(&p, |_| {
            chunks += 1;
            false
        })
        .unwrap();
        assert!(res.is_none());
        assert_eq!(chunks, 1);
    }
}
