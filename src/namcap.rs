//! namcap — package sanity checker.
//!
//! `namcap` audits a built package's metadata and file list for common
//! packaging mistakes: invalid names, missing license/url, malformed
//! dependency specs, duplicate or unsafe paths, undeclared backup files,
//! and empty directories. This module implements the text-level checks;
//! ELF-level checks (unneeded .so deps) are out of scope.

use crate::pkgdb::PackageEntry;

/// Severity of a namcap finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Style nit — package builds fine.
    Info,
    /// Likely packaging bug.
    Warning,
    /// Broken or policy-violating package.
    Error,
}

/// A single namcap finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Severity.
    pub severity: Severity,
    /// Short rule identifier (e.g. `pkgname`, `dupfiles`).
    pub rule: &'static str,
    /// Human-readable message.
    pub message: String,
}

/// Files shipped by the package, plus packaging metadata.
#[derive(Debug, Default)]
pub struct PackageFiles {
    /// Parsed `.PKGINFO` metadata.
    pub meta: PackageEntry,
    /// All files in the package (paths relative to `/`, no leading `/`).
    pub files: Vec<String>,
    /// Directories present (inferred from file paths when empty).
    pub dirs: Vec<String>,
    /// Files declared as backups in `.BUILDINFO`.
    pub backups: Vec<String>,
    /// `.INSTALL` scriptlet name, if any.
    pub install_scriptlet: Option<String>,
}

/// Validate a pacman package name per Arch packaging standards.
pub fn valid_pkgname(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '@' | '.' | '_' | '+' | '-')
        })
}

/// Validate a `pkgver` (no hyphens, no whitespace). Accepts a full
/// `epoch:pkgver-pkgrel` version string — only the pkgver portion is
/// checked.
pub fn valid_pkgver(ver: &str) -> bool {
    let v = ver.rsplit_once('-').map(|(a, _)| a).unwrap_or(ver);
    let v = v.split_once(':').map(|(_, r)| r).unwrap_or(v);
    !v.is_empty() && !v.contains('-') && !v.chars().any(|c| c.is_whitespace())
}

/// Validate a dependency spec: `name`, `name>=1.0`, `name<2`, `name=1.0`,
/// `name<=1.0` — epoch/pkgrel forms also allowed.
pub fn valid_dep(dep: &str) -> bool {
    let name = dep.split(['<', '>', '=']).next().unwrap_or("");
    valid_pkgname(name)
}

/// Run all namcap checks over `pkg`.
pub fn check_package(pkg: &PackageFiles) -> Vec<Finding> {
    let mut out = Vec::new();
    let m = &pkg.meta;

    // --- metadata checks ---
    if !valid_pkgname(&m.name) {
        out.push(Finding {
            severity: Severity::Error,
            rule: "pkgname",
            message: format!("invalid package name {:?}", m.name),
        });
    }
    if !valid_pkgver(&m.version) {
        out.push(Finding {
            severity: Severity::Error,
            rule: "pkgver",
            message: format!("pkgver {:?} contains '-' or whitespace", m.version),
        });
    }
    if m.licenses.is_empty() {
        out.push(Finding {
            severity: Severity::Error,
            rule: "license",
            message: "no license declared".into(),
        });
    }
    if m.url.is_empty() {
        out.push(Finding {
            severity: Severity::Warning,
            rule: "url",
            message: "no url declared".into(),
        });
    }
    for dep in m.depends.iter().chain(m.optdepends.iter()) {
        if !valid_dep(dep) {
            out.push(Finding {
                severity: Severity::Warning,
                rule: "depend",
                message: format!("malformed dependency spec {dep:?}"),
            });
        }
    }

    // --- file list checks ---
    let mut seen = std::collections::BTreeSet::new();
    for f in &pkg.files {
        if f.starts_with('/') {
            out.push(Finding {
                severity: Severity::Error,
                rule: "abspath",
                message: format!("file path {f:?} must be relative"),
            });
        }
        if f.split('/').any(|seg| seg == "..") {
            out.push(Finding {
                severity: Severity::Error,
                rule: "dotdot",
                message: format!("file path {f:?} contains '..'"),
            });
        }
        if !seen.insert(f.as_str()) {
            out.push(Finding {
                severity: Severity::Warning,
                rule: "dupfiles",
                message: format!("duplicate file entry {f:?}"),
            });
        }
    }

    // Empty directories (explicit list entries ending in '/').
    for d in &pkg.dirs {
        if d.ends_with('/') && !pkg.files.iter().any(|f| f.starts_with(d.as_str())) {
            out.push(Finding {
                severity: Severity::Info,
                rule: "emptydir",
                message: format!("directory {d:?} ships no files"),
            });
        }
    }

    // Backup files under /etc must be declared in .BUILDINFO.
    for f in &pkg.files {
        if f.starts_with("etc/") && !pkg.backups.iter().any(|b| b == f) {
            out.push(Finding {
                severity: Severity::Warning,
                rule: "backup",
                message: format!("config file {f:?} under etc/ not declared as backup"),
            });
        }
    }

    // Scriptlet present but suspiciously named.
    if let Some(s) = &pkg.install_scriptlet {
        if !(s.ends_with(".install") || s.contains("install")) {
            out.push(Finding {
                severity: Severity::Info,
                rule: "scriptlet",
                message: format!("install scriptlet {s:?} has unusual name"),
            });
        }
    }

    out.sort_by(|a, b| a.rule.cmp(b.rule).then(a.message.cmp(&b.message)));
    out
}

/// Count findings by severity.
pub fn summarize(findings: &[Finding]) -> (usize, usize, usize) {
    let mut counts = (0, 0, 0);
    for f in findings {
        match f.severity {
            Severity::Info => counts.0 += 1,
            Severity::Warning => counts.1 += 1,
            Severity::Error => counts.2 += 1,
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good_pkg() -> PackageFiles {
        PackageFiles {
            meta: PackageEntry {
                name: "foo".into(),
                version: "1.0-1".into(),
                licenses: vec!["MIT".into()],
                url: "https://example.com".into(),
                depends: vec!["glibc".into()],
                ..Default::default()
            },
            files: vec!["usr/bin/foo".into(), "usr/share/foo/data".into()],
            backups: vec![],
            ..Default::default()
        }
    }

    #[test]
    fn test_valid_names() {
        assert!(valid_pkgname("foo"));
        assert!(valid_pkgname("foo-bar_baz+qux@1.0"));
        assert!(!valid_pkgname("Foo"));
        assert!(!valid_pkgname("-foo"));
        assert!(!valid_pkgname(""));
        assert!(valid_pkgver("1.0"));
        assert!(valid_pkgver("1:2.0-3"));
        assert!(!valid_pkgver("1.0 beta-1"));
        assert!(!valid_pkgver("1.0-1-2"));
        assert!(valid_dep("glibc>=2.0"));
        assert!(valid_dep("foo"));
        assert!(!valid_dep("Bad Name"));
    }

    #[test]
    fn test_clean_package_no_errors() {
        let findings = check_package(&good_pkg());
        assert_eq!(summarize(&findings).2, 0);
    }

    #[test]
    fn test_metadata_errors() {
        let mut pkg = good_pkg();
        pkg.meta.name = "Bad Name".into();
        pkg.meta.licenses.clear();
        let findings = check_package(&pkg);
        let rules: Vec<_> = findings.iter().map(|f| f.rule).collect();
        assert!(rules.contains(&"pkgname"));
        assert!(rules.contains(&"license"));
    }

    #[test]
    fn test_file_violations() {
        let mut pkg = good_pkg();
        pkg.files = vec![
            "/abs/path".into(),
            "usr/../evil".into(),
            "usr/bin/foo".into(),
            "usr/bin/foo".into(),
        ];
        let findings = check_package(&pkg);
        let rules: Vec<_> = findings.iter().map(|f| f.rule).collect();
        assert!(rules.contains(&"abspath"));
        assert!(rules.contains(&"dotdot"));
        assert!(rules.contains(&"dupfiles"));
    }

    #[test]
    fn test_backup_detection() {
        let mut pkg = good_pkg();
        pkg.files.push("etc/foo.conf".into());
        let findings = check_package(&pkg);
        assert!(findings.iter().any(|f| f.rule == "backup"));
        pkg.backups.push("etc/foo.conf".into());
        let findings = check_package(&pkg);
        assert!(!findings.iter().any(|f| f.rule == "backup"));
    }
}
