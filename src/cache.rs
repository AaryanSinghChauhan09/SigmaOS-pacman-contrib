//! paccache — package cache cleanup policy.
//!
//! Upstream paccache keeps the N most recent versions of each package
//! and removes older ones, with options for keeping installed versions.
//! This port computes the cleanup plan from cache file metadata.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Cache file entry: path + mtime.
#[derive(Debug, Clone)]
pub struct CacheFile {
    /// Full path.
    pub path: std::path::PathBuf,
    /// File name (e.g. `foo-1.0-1-x86_64.pkg.tar.zst`).
    pub name: String,
    /// Modification time (unix secs).
    pub mtime: i64,
    /// Size bytes.
    pub size: u64,
}

/// Cleanup policy options.
#[derive(Debug, Clone)]
pub struct CachePolicy {
    /// Keep N most recent versions per package (default 3).
    pub keep_versions: usize,
    /// Also keep currently-installed versions (default true).
    pub keep_installed: bool,
    /// Remove uninstalled package files entirely? (paccache -r)
    pub remove_uninstalled: bool,
}

impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            keep_versions: 3,
            keep_installed: true,
            remove_uninstalled: false,
        }
    }
}

/// A cleanup plan: files to keep vs delete.
#[derive(Debug, Default)]
pub struct CleanupPlan {
    /// Files to keep.
    pub keep: Vec<CacheFile>,
    /// Files to delete.
    pub delete: Vec<CacheFile>,
}

impl CleanupPlan {
    /// Bytes freed by deletion.
    pub fn freed_bytes(&self) -> u64 {
        self.delete.iter().map(|f| f.size).sum()
    }
    /// Human-readable summary.
    pub fn summary(&self) -> String {
        format!(
            "keep {} files ({} MB), delete {} files ({} MB)",
            self.keep.len(),
            self.keep.iter().map(|f| f.size).sum::<u64>() / 1_000_000,
            self.delete.len(),
            self.freed_bytes() / 1_000_000
        )
    }
}

/// Package name from filename: `foo-1.0-1-x86_64.pkg.tar.zst` → `foo`.
/// (Splits on first `-` followed by digit-starting version.)
pub fn pkgname_from_filename(name: &str) -> String {
    // Strip compression suffixes.
    let stem = name
        .strip_suffix(".pkg.tar.zst")
        .or_else(|| name.strip_suffix(".pkg.tar.xz"))
        .or_else(|| name.strip_suffix(".pkg.tar.gz"))
        .or_else(|| name.strip_suffix(".pkg.tar.bz2"))
        .unwrap_or(name);
    // Find first '-' where next char is a digit (version start).
    let bytes = stem.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            return stem[..i].to_string();
        }
    }
    stem.to_string()
}

/// Age of a file in days since mtime.
pub fn package_age_days(mtime: i64) -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    ((now - mtime) / 86400).max(0)
}

/// Compute cleanup plan for cache files.
///
/// Groups by package name, sorts by mtime desc, keeps N newest +
/// installed versions, deletes the rest.
pub fn cleanup_plan(
    files: &[CacheFile],
    policy: &CachePolicy,
    installed: &BTreeMap<String, String>,
) -> CleanupPlan {
    let mut by_pkg: BTreeMap<String, Vec<&CacheFile>> = BTreeMap::new();
    for f in files {
        by_pkg
            .entry(pkgname_from_filename(&f.name))
            .or_default()
            .push(f);
    }
    let mut plan = CleanupPlan::default();
    for (pkg, mut versions) in by_pkg {
        // Newest first.
        versions.sort_by_key(|v| std::cmp::Reverse(v.mtime));
        let installed_ver = installed.get(&pkg);
        let mut kept = 0usize;
        for v in versions {
            let is_installed = installed_ver
                .map(|iv| v.name == iv.as_str())
                .unwrap_or(false);
            let keep = kept < policy.keep_versions || (policy.keep_installed && is_installed);
            if keep {
                plan.keep.push(v.clone());
                kept += 1;
            } else {
                plan.delete.push(v.clone());
            }
        }
    }
    // Sort plan deterministically.
    plan.keep.sort_by(|a, b| a.path.cmp(&b.path));
    plan.delete.sort_by(|a, b| a.path.cmp(&b.path));
    plan
}

/// Scan a cache directory for `*.pkg.tar.*` files.
pub fn scan_cache_dir(dir: &Path) -> Result<Vec<CacheFile>, crate::ContribError> {
    let mut files = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().to_string();
        if name.ends_with(".pkg.tar.zst")
            || name.ends_with(".pkg.tar.xz")
            || name.ends_with(".pkg.tar.gz")
        {
            let meta = e.metadata()?;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            files.push(CacheFile {
                path: e.path(),
                name,
                mtime,
                size: meta.len(),
            });
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, mtime: i64) -> CacheFile {
        CacheFile {
            path: Path::new("/cache").join(name),
            name: name.into(),
            mtime,
            size: 1000,
        }
    }

    #[test]
    fn test_pkgname_extract() {
        assert_eq!(pkgname_from_filename("foo-1.0-1-x86_64.pkg.tar.zst"), "foo");
        assert_eq!(
            pkgname_from_filename("linux-6.1.0-1-x86_64.pkg.tar.xz"),
            "linux"
        );
        assert_eq!(
            pkgname_from_filename("a-b-c-1.0-1-any.pkg.tar.zst"),
            "a-b-c"
        );
    }

    #[test]
    fn test_cleanup_keeps_n() {
        let files = vec![
            f("foo-3.0-1-x86_64.pkg.tar.zst", 3000),
            f("foo-2.0-1-x86_64.pkg.tar.zst", 2000),
            f("foo-1.0-1-x86_64.pkg.tar.zst", 1000),
            f("foo-0.9-1-x86_64.pkg.tar.zst", 500),
        ];
        let policy = CachePolicy {
            keep_versions: 2,
            keep_installed: false,
            remove_uninstalled: false,
        };
        let plan = cleanup_plan(&files, &policy, &BTreeMap::new());
        assert_eq!(plan.keep.len(), 2);
        assert_eq!(plan.delete.len(), 2);
        // Newest kept.
        assert!(plan.keep.iter().any(|f| f.name.contains("3.0")));
        assert!(plan.keep.iter().any(|f| f.name.contains("2.0")));
    }

    #[test]
    fn test_keep_installed() {
        let files = vec![
            f("foo-2.0-1-x86_64.pkg.tar.zst", 2000),
            f("foo-1.0-1-x86_64.pkg.tar.zst", 1000),
        ];
        let mut installed = BTreeMap::new();
        installed.insert(
            "foo".to_string(),
            "foo-1.0-1-x86_64.pkg.tar.zst".to_string(),
        );
        let policy = CachePolicy {
            keep_versions: 0,
            keep_installed: true,
            remove_uninstalled: false,
        };
        let plan = cleanup_plan(&files, &policy, &installed);
        // 1.0 is installed → kept despite keep_versions=0.
        assert_eq!(plan.keep.len(), 1);
        assert!(plan.keep[0].name.contains("1.0"));
    }
}
