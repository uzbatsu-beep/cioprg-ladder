//! Bounded read-only discovery and reproducible LST content fingerprints.
//! FNV-1a is an accidental-change detector, not a cryptographic integrity proof.
use std::{fs, io::{self, Read}, path::{Path, PathBuf}};

pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fingerprint { pub bytes: u64, pub fnv1a64: u64 }
impl Fingerprint {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let hash=bytes.iter().fold(0xcbf29ce484222325u64,|hash,b|(hash^u64::from(*b)).wrapping_mul(0x100000001b3));
        Self {bytes:bytes.len() as u64,fnv1a64:hash}
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        Self::read_limit(path, MAX_FILE_BYTES)
    }
    fn read_limit(path: &Path, limit: u64) -> io::Result<Self> {
        let meta = fs::metadata(path)?;
        if !meta.is_file() || meta.len() > limit {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Not a regular file or fingerprint size limit"));
        }
        let mut file = fs::File::open(path)?;
        let before = file.metadata()?;
        let mut bytes = 0u64;
        let mut hash = 0xcbf29ce484222325u64;
        let mut buf = [0u8; 32768];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 { break; }
            bytes += n as u64;
            if bytes > limit { return Err(io::Error::new(io::ErrorKind::InvalidData, "Fingerprint size limit")); }
            for b in &buf[..n] { hash = (hash ^ u64::from(*b)).wrapping_mul(0x100000001b3); }
        }
        let after = file.metadata()?;
        if bytes != before.len() || bytes != after.len() || before.modified().ok() != after.modified().ok() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "File changed during fingerprint"));
        }
        Ok(Self { bytes, fnv1a64: hash })
    }
    pub fn display(self) -> String { format!("{} B · FNV-1a64 {:016x}", self.bytes, self.fnv1a64) }
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub entries: usize, pub candidates: usize, pub depth: usize, pub bytes: u64,
}
impl Default for Limits {
    fn default() -> Self { Self { entries: 20_000, candidates: 1000, depth: 32, bytes: 256 * 1024 * 1024 } }
}
#[derive(Clone, Debug)]
pub struct Candidate { pub path: PathBuf, pub fingerprint: Option<Fingerprint>, pub error: Option<String> }
#[derive(Debug, Default)]
pub struct Scan {
    pub candidates: Vec<Candidate>, pub visited: usize, pub bytes: u64,
    pub skipped_links: usize, pub errors: usize, pub diagnostics: Vec<String>, pub truncated: bool,
}
impl Scan {
    fn issue(&mut self, path: &Path, error: impl std::fmt::Display) {
        self.errors += 1;
        if self.diagnostics.len() < 20 { self.diagnostics.push(format!("{}: {error}", path.display())); }
    }
    pub fn matching(&self, fingerprint: Fingerprint) -> impl Iterator<Item=&Candidate> {
        self.candidates.iter().filter(move |c| c.fingerprint == Some(fingerprint))
    }
}
fn is_link(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() { return true; }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        // Includes junctions and other reparse points.
        if meta.file_attributes() & 0x400 != 0 { return true; }
    }
    false
}

/// Explicit root, no symlink/reparse traversal beneath it. Never writes or parses files.
/// Results sorted by path; partial results and failures are reported, never hidden.
pub fn scan(root: &Path, limits: Limits) -> io::Result<Scan> {
    let root = fs::canonicalize(root)?;
    if !fs::metadata(&root)?.is_dir() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "Expected directory")); }
    let mut out = Scan::default();
    let mut dirs = vec![(root, 0usize)];
    'walk: while let Some((dir, depth)) = dirs.pop() {
        let children = match fs::read_dir(&dir) {
            Ok(v) => v, Err(e) => { out.issue(&dir, e); continue; }
        };
        for child in children {
            if out.visited >= limits.entries { out.truncated = true; break 'walk; }
            out.visited += 1;
            let entry = match child { Ok(e) => e, Err(e) => { out.issue(&dir, e); continue; } };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) { Ok(m) => m, Err(e) => { out.issue(&path, e); continue; } };
            if is_link(&meta) { out.skipped_links += 1; continue; }
            if meta.is_dir() {
                if depth < limits.depth { dirs.push((path, depth + 1)); } else { out.truncated = true; }
                continue;
            }
            if !meta.is_file() || !path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("CIOPRG.LST")) { continue; }
            if out.candidates.len() >= limits.candidates { out.truncated = true; break 'walk; }
            let remaining = limits.bytes.saturating_sub(out.bytes);
            let (fingerprint, error) = if meta.len() > remaining {
                out.truncated = true;
                (None, Some("Scan byte budget exceeded".to_owned()))
            } else if meta.len() > MAX_FILE_BYTES {
                (None, Some("Fingerprint file size limit".to_owned()))
            } else {
                // Charge the admitted read budget, including a failed/changed file.
                // Cap each read by its observed size to bound cumulative attempted bytes.
                out.bytes += meta.len();
                match Fingerprint::read_limit(&path, meta.len()) {
                    Ok(f) => (Some(f), None),
                    Err(e) => (None, Some(e.to_string())),
                }
            };
            if let Some(e) = &error { out.issue(&path, e); }
            out.candidates.push(Candidate { path, fingerprint, error });
        }
    }
    out.candidates.sort_by(|a,b| a.path.cmp(&b.path));
    Ok(out)
}
