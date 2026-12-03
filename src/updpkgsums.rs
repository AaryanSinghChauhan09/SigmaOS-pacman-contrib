//! updpkgsums — recompute package file integrity digests.
//!
//! `updpkgsums` refreshes the recorded checksums of files shipped by a
//! locally built package. This module provides the digest core: read each
//! file, compute MD5 and SHA-256, and emit `sha256sum`-compatible lines.

use md5::Digest as _;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Integrity digests for a single file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDigest {
    /// File path as recorded (the path given by the caller).
    pub path: PathBuf,
    /// File size in bytes.
    pub size: u64,
    /// Lowercase hex MD5 digest.
    pub md5: String,
    /// Lowercase hex SHA-256 digest.
    pub sha256: String,
}

/// Compute MD5 and SHA-256 digests for `path`.
pub fn digest_file(path: &Path) -> std::io::Result<FileDigest> {
    let mut f = std::fs::File::open(path)?;
    let mut md5 = md5::Md5::new();
    let mut sha = sha2::Sha256::new();
    let mut buf = [0u8; 8192];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        md5.update(&buf[..n]);
        sha.update(&buf[..n]);
        size += n as u64;
    }
    Ok(FileDigest {
        path: path.to_path_buf(),
        size,
        md5: format!("{:x}", md5.finalize()),
        sha256: format!("{:x}", sha.finalize()),
    })
}

/// Compute digests for every path in `paths`, preserving order.
pub fn digest_all(paths: &[PathBuf]) -> std::io::Result<Vec<FileDigest>> {
    paths.iter().map(|p| digest_file(p)).collect()
}

/// Render a digest in `sha256sum`-compatible format: `<hash>  <path>`.
pub fn to_sums_line(d: &FileDigest) -> String {
    format!("{}  {}", d.sha256, d.path.display())
}

/// Render all digests as a sums file body.
pub fn to_sums_file(digests: &[FileDigest]) -> String {
    let mut out = String::new();
    for d in digests {
        out.push_str(&to_sums_line(d));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_digest_known_content() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("hello.txt");
        std::fs::write(&f, b"hello").unwrap();
        let d = digest_file(&f).unwrap();
        assert_eq!(d.size, 5);
        // sha256("hello")
        assert_eq!(
            d.sha256,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        // md5("hello")
        assert_eq!(d.md5, "5d41402abc4b2a76b9719d911017c592");
    }

    #[test]
    fn test_digest_all_and_sums() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"yy").unwrap();
        let ds = digest_all(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(ds.len(), 2);
        assert_ne!(ds[0].sha256, ds[1].sha256);
        let sums = to_sums_file(&ds);
        assert_eq!(sums.lines().count(), 2);
        assert!(sums.contains("  "));
    }

    #[test]
    fn test_digest_missing_file_errors() {
        assert!(digest_file(Path::new("/nonexistent/sigmaos")).is_err());
    }
}
