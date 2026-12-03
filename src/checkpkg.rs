//! `checkpkg`-style linting for built packages.
//!
//! Given a package's `.PKGINFO` fields and its file list (path + mode),
//! run deterministic checks: metadata sanity, file permissions, VCS
//! leftovers, empty dirs, duplicate paths, and path escapes.

use std::collections::BTreeSet;

/// Severity of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Almost certainly a packaging bug.
    Error,
    /// Suspicious but may be intentional.
    Warning,
    /// Informational.
    Info,
}

/// A single lint finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Severity level.
    pub severity: Severity,
    /// Check identifier (e.g. "pkgname", "perms").
    pub check: &'static str,
    /// Human-readable description.
    pub message: String,
}

/// `.PKGINFO`-equivalent metadata for a built package.
#[derive(Debug, Clone, Default)]
pub struct PkgMeta {
    /// Package name (must match [a-z0-9@._+-]).
    pub pkgname: String,
    /// Upstream version (no hyphens allowed).
    pub pkgver: String,
    /// Package release (digits and dots).
    pub pkgrel: String,
    /// Target architecture.
    pub arch: String,
    /// SPDX-style license identifiers.
    pub license: Vec<String>,
    /// Runtime dependencies.
    pub depend: Vec<String>,
    /// Whether .PKGINFO itself was present in the archive.
    pub has_pkginfo: bool,
}

/// One file in the package payload.
#[derive(Debug, Clone)]
pub struct PkgFile {
    /// Archive-relative path, no leading `/`.
    pub path: String,
    /// Unix mode bits.
    pub mode: u32,
    /// True for directories.
    pub is_dir: bool,
    /// Symlink target, if any.
    pub symlink_target: Option<String>,
}

impl PkgFile {
    /// Regular file entry.
    pub fn new(path: impl Into<String>, mode: u32) -> Self {
        Self {
            path: path.into(),
            mode,
            is_dir: false,
            symlink_target: None,
        }
    }
    /// Directory entry.
    pub fn dir(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            mode: 0o40755,
            is_dir: true,
            symlink_target: None,
        }
    }
    /// Symlink entry with target.
    pub fn symlink(path: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            mode: 0o120777,
            is_dir: false,
            symlink_target: Some(target.into()),
        }
    }
}

/// Valid package name chars: lowercase alnum plus `@._+-`.
fn valid_pkgname(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c))
}

/// pkgver must not contain hyphens and must start alphanumeric.
fn valid_pkgver(ver: &str) -> bool {
    !ver.is_empty()
        && !ver.contains('-')
        && ver
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
}

fn valid_pkgrel(rel: &str) -> bool {
    !rel.is_empty() && rel.chars().all(|c| c.is_ascii_digit() || c == '.')
}

const VCS_DIRS: &[&str] = &[".git", ".svn", ".hg", ".bzr"];

/// Run all checks; returns findings sorted by severity then check name.
pub fn check_package(meta: &PkgMeta, files: &[PkgFile]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut push = |severity: Severity, check: &'static str, message: String| {
        out.push(Finding {
            severity,
            check,
            message,
        });
    };

    // --- Metadata checks ---
    if !meta.has_pkginfo {
        push(
            Severity::Error,
            "pkginfo",
            "missing .PKGINFO in archive".into(),
        );
    }
    if !valid_pkgname(&meta.pkgname) {
        push(
            Severity::Error,
            "pkgname",
            format!("invalid package name '{}'", meta.pkgname),
        );
    }
    if !valid_pkgver(&meta.pkgver) {
        push(
            Severity::Error,
            "pkgver",
            format!(
                "invalid pkgver '{}' (no hyphens, alphanumeric start)",
                meta.pkgver
            ),
        );
    }
    if !valid_pkgrel(&meta.pkgrel) {
        push(
            Severity::Warning,
            "pkgrel",
            format!("unusual pkgrel '{}'", meta.pkgrel),
        );
    }
    if meta.arch.is_empty() {
        push(Severity::Error, "arch", "missing arch field".into());
    }
    if meta.license.is_empty() {
        push(Severity::Warning, "license", "no license declared".into());
    }
    for dep in &meta.depend {
        if dep.contains(' ') {
            push(
                Severity::Warning,
                "depend",
                format!("dependency '{dep}' contains whitespace"),
            );
        }
    }

    // --- File checks ---
    let mut seen = BTreeSet::new();
    let mut dir_paths: BTreeSet<String> = BTreeSet::new();
    for f in files {
        if !seen.insert(f.path.clone()) {
            push(
                Severity::Error,
                "duplicate",
                format!("duplicate file path '{}'", f.path),
            );
        }
        if f.path.starts_with('/') || f.path.split('/').any(|c| c == "..") {
            push(
                Severity::Error,
                "path-escape",
                format!("path '{}' escapes package root", f.path),
            );
        }
        for vcs in VCS_DIRS {
            if f.path.split('/').any(|c| c == *vcs) {
                push(
                    Severity::Warning,
                    "vcs-leftover",
                    format!("VCS metadata dir '{vcs}' in '{}'", f.path),
                );
            }
        }
        if f.is_dir {
            dir_paths.insert(f.path.trim_end_matches('/').to_string());
            continue;
        }
        // World-writable regular file.
        if f.mode & 0o002 != 0 {
            push(
                Severity::Warning,
                "perms",
                format!(
                    "world-writable file '{}' (mode {:o})",
                    f.path,
                    f.mode & 0o7777
                ),
            );
        }
        // Symlink checks.
        if let Some(target) = &f.symlink_target {
            if target.starts_with('/') {
                push(
                    Severity::Info,
                    "symlink",
                    format!("absolute symlink '{}' -> '{target}'", f.path),
                );
            }
            if target.split('/').any(|c| c == "..") {
                push(
                    Severity::Warning,
                    "symlink",
                    format!("symlink '{}' escapes via '..'", f.path),
                );
            }
        }
    }

    // Empty directories: a dir with no children in the file list.
    let file_set: BTreeSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
    for d in &dir_paths {
        let prefix = format!("{d}/");
        if !file_set.iter().any(|p| p.starts_with(&prefix)) {
            push(
                Severity::Info,
                "empty-dir",
                format!("empty directory '{d}/'"),
            );
        }
    }

    out.sort_by(|a, b| {
        (a.severity as u8, a.check, &a.message).cmp(&(b.severity as u8, b.check, &b.message))
    });
    // Severity enum needs Ord-friendly ordering; derive ordering manually.
    out.sort_by_key(|f| (severity_rank(f.severity), f.check, f.message.clone()));
    out
}

fn severity_rank(s: Severity) -> u8 {
    match s {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

/// Convenience: count findings by severity.
pub fn summarize(findings: &[Finding]) -> (usize, usize, usize) {
    let mut e = 0;
    let mut w = 0;
    let mut i = 0;
    for f in findings {
        match f.severity {
            Severity::Error => e += 1,
            Severity::Warning => w += 1,
            Severity::Info => i += 1,
        }
    }
    (e, w, i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good_meta() -> PkgMeta {
        PkgMeta {
            pkgname: "hello".into(),
            pkgver: "1.0".into(),
            pkgrel: "1".into(),
            arch: "x86_64".into(),
            license: vec!["MIT".into()],
            depend: vec![],
            has_pkginfo: true,
        }
    }

    #[test]
    fn clean_package_has_no_errors() {
        // Arrange
        let files = vec![
            PkgFile::new("usr/bin/hello", 0o100755),
            PkgFile::dir("usr/bin"),
            PkgFile::dir("usr"),
        ];
        // Act
        let f = check_package(&good_meta(), &files);
        // Assert
        assert!(f.iter().all(|x| x.severity != Severity::Error));
        let (e, _, _) = summarize(&f);
        assert_eq!(e, 0);
    }

    #[test]
    fn missing_pkginfo_is_error() {
        // Arrange
        let mut m = good_meta();
        m.has_pkginfo = false;
        // Act
        let f = check_package(&m, &[]);
        // Assert
        assert!(f
            .iter()
            .any(|x| x.check == "pkginfo" && x.severity == Severity::Error));
    }

    #[test]
    fn invalid_names_flagged() {
        // Arrange
        let mut m = good_meta();
        m.pkgname = "Bad_Name".into();
        m.pkgver = "1.0-rc1".into(); // hyphen not allowed in pkgver
                                     // Act
        let f = check_package(&m, &[]);
        // Assert
        assert!(f
            .iter()
            .any(|x| x.check == "pkgname" && x.severity == Severity::Error));
        assert!(f
            .iter()
            .any(|x| x.check == "pkgver" && x.severity == Severity::Error));
    }

    #[test]
    fn world_writable_and_vcs_flagged() {
        // Arrange
        let files = vec![
            PkgFile::new("etc/passwd", 0o100666),
            PkgFile::new("usr/lib/.git/config", 0o100644),
        ];
        // Act
        let f = check_package(&good_meta(), &files);
        // Assert
        assert!(f.iter().any(|x| x.check == "perms"));
        assert!(f.iter().any(|x| x.check == "vcs-leftover"));
    }

    #[test]
    fn duplicate_and_escape_flagged() {
        // Arrange
        let files = vec![
            PkgFile::new("a", 0o100644),
            PkgFile::new("a", 0o100644),
            PkgFile::new("../evil", 0o100644),
        ];
        // Act
        let f = check_package(&good_meta(), &files);
        // Assert
        assert!(f
            .iter()
            .any(|x| x.check == "duplicate" && x.severity == Severity::Error));
        assert!(f
            .iter()
            .any(|x| x.check == "path-escape" && x.severity == Severity::Error));
    }

    #[test]
    fn empty_dir_reported() {
        // Arrange
        let files = vec![
            PkgFile::dir("opt/empty"),
            PkgFile::dir("opt"),
            PkgFile::new("opt/tool", 0o100755),
        ];
        // Act
        let f = check_package(&good_meta(), &files);
        // Assert
        assert!(f
            .iter()
            .any(|x| x.check == "empty-dir" && x.message.contains("opt/empty")));
    }

    #[test]
    fn absolute_symlink_is_info() {
        // Arrange
        let files = vec![PkgFile::symlink(
            "usr/lib/libfoo.so",
            "/usr/lib/libfoo.so.1",
        )];
        // Act
        let f = check_package(&good_meta(), &files);
        // Assert
        assert!(f
            .iter()
            .any(|x| x.check == "symlink" && x.severity == Severity::Info));
    }
}
