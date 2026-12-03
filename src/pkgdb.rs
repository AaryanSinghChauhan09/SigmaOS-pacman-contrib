//! Package database model — pacman desc/syncdb parsing.

use std::collections::BTreeMap;

/// A package entry from a pacman db desc file.
#[derive(Debug, Clone, Default)]
pub struct PackageEntry {
    /// Package name.
    pub name: String,
    /// Version (`epoch:pkgver-pkgrel`).
    pub version: String,
    /// Architecture.
    pub arch: String,
    /// Build date (unix).
    pub build_date: i64,
    /// Install date (unix, localdb only).
    pub install_date: i64,
    /// Description.
    pub description: String,
    /// URL.
    pub url: String,
    /// Licenses.
    pub licenses: Vec<String>,
    /// Dependencies.
    pub depends: Vec<String>,
    /// Optional dependencies.
    pub optdepends: Vec<String>,
    /// Provides.
    pub provides: Vec<String>,
    /// Conflicts.
    pub conflicts: Vec<String>,
    /// Replaces.
    pub replaces: Vec<String>,
    /// Installed size bytes.
    pub isize: u64,
    /// Download size bytes.
    pub csize: u64,
    /// Packager.
    pub packager: String,
}

/// Parse a pacman `desc` file (localdb or syncdb entry).
///
/// Format: `%NAME%\n<value>\n%VERSION%\n<value>\n...` with `%DEPENDS%`
/// followed by newline-separated deps.
pub fn parse_syncdb_desc(text: &str) -> Result<PackageEntry, crate::ContribError> {
    let mut p = PackageEntry::default();
    let lines = text.lines();
    let mut field: Option<String> = None;
    let mut list_target: Option<&'static str> = None;
    for line in lines {
        let t = line.trim();
        if t.starts_with('%') && t.ends_with('%') {
            field = Some(t[1..t.len() - 1].to_string());
            list_target = match field.as_deref() {
                Some("DEPENDS") => Some("depends"),
                Some("OPTDEPENDS") => Some("optdepends"),
                Some("PROVIDES") => Some("provides"),
                Some("CONFLICTS") => Some("conflicts"),
                Some("REPLACES") => Some("replaces"),
                Some("LICENSE") => Some("licenses"),
                _ => None,
            };
            continue;
        }
        let f = field.clone().unwrap_or_default();
        match list_target {
            Some("depends") => {
                if !t.is_empty() {
                    p.depends.push(t.to_string());
                }
                continue;
            }
            Some("optdepends") => {
                if !t.is_empty() {
                    p.optdepends.push(t.to_string());
                }
                continue;
            }
            Some("provides") => {
                if !t.is_empty() {
                    p.provides.push(t.to_string());
                }
                continue;
            }
            Some("conflicts") => {
                if !t.is_empty() {
                    p.conflicts.push(t.to_string());
                }
                continue;
            }
            Some("replaces") => {
                if !t.is_empty() {
                    p.replaces.push(t.to_string());
                }
                continue;
            }
            Some("licenses") => {
                if !t.is_empty() {
                    p.licenses.push(t.to_string());
                }
                continue;
            }
            _ => {}
        }
        if t.is_empty() && f.is_empty() {
            continue;
        }
        match f.as_str() {
            "NAME" => p.name = t.to_string(),
            "VERSION" => p.version = t.to_string(),
            "ARCH" => p.arch = t.to_string(),
            "BUILDDATE" => p.build_date = t.parse().unwrap_or(0),
            "INSTALLDATE" => p.install_date = t.parse().unwrap_or(0),
            "DESC" => p.description = t.to_string(),
            "URL" => p.url = t.to_string(),
            "ISIZE" => p.isize = t.parse().unwrap_or(0),
            "CSIZE" => p.csize = t.parse().unwrap_or(0),
            "PACKAGER" => p.packager = t.to_string(),
            _ => {}
        }
        list_target = None;
        field = None;
    }
    Ok(p)
}

/// Parse `.PKGINFO` from an uncompressed package archive text.
pub fn parse_pkginfo(text: &str) -> PackageEntry {
    // .PKGINFO is `key = value` format.
    let mut p = PackageEntry::default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim() {
                "pkgname" => p.name = v.to_string(),
                "pkgver" => p.version = v.to_string(),
                "arch" => p.arch = v.to_string(),
                "pkgdesc" => p.description = v.to_string(),
                "url" => p.url = v.to_string(),
                "builddate" => p.build_date = v.parse().unwrap_or(0),
                "packager" => p.packager = v.to_string(),
                "size" => p.isize = v.parse().unwrap_or(0),
                "license" => {
                    for lic in v.split_whitespace() {
                        p.licenses.push(lic.to_string());
                    }
                }
                "depend" => p.depends.push(v.to_string()),
                "optdepend" => p.optdepends.push(v.to_string()),
                "provides" => p.provides.push(v.to_string()),
                "conflict" => p.conflicts.push(v.to_string()),
                "replaces" => p.replaces.push(v.to_string()),
                _ => {}
            }
        }
    }
    p
}

/// A parsed sync db (name → entries).
#[derive(Debug, Default)]
pub struct RepoDb {
    /// Packages by name.
    pub packages: std::collections::BTreeMap<String, Vec<PackageEntry>>,
}

impl RepoDb {
    /// Add an entry.
    pub fn add(&mut self, p: PackageEntry) {
        self.packages.entry(p.name.clone()).or_default().push(p);
    }
    /// Get all versions of a package.
    pub fn get(&self, name: &str) -> Option<&Vec<PackageEntry>> {
        self.packages.get(name)
    }
    /// All package names.
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.packages.keys()
    }
}

/// Load a directory of pacman `desc` files into a [`RepoDb`].
///
/// Every regular file directly inside `dir` is parsed with
/// [`parse_syncdb_desc`]; files that fail to parse are skipped. This
/// covers both localdb layouts (`local/<pkg>/desc`) — pass the per-package
/// dir's parent won't work — and flat syncdb extracts where each file is
/// one package entry. For nested localdb layouts use [`load_localdb`].
pub fn load_db_dir(dir: &std::path::Path) -> std::io::Result<RepoDb> {
    let mut db = RepoDb::default();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file() {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(p) = parse_syncdb_desc(&text) {
                if !p.name.is_empty() {
                    db.add(p);
                }
            }
        }
    }
    Ok(db)
}

/// Load a pacman localdb (`local/<pkgname>/desc` layout).
pub fn load_localdb(dir: &std::path::Path) -> std::io::Result<BTreeMap<String, PackageEntry>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let desc = entry.path().join("desc");
        if desc.is_file() {
            if let Ok(text) = std::fs::read_to_string(&desc) {
                if let Ok(p) = parse_syncdb_desc(&text) {
                    if !p.name.is_empty() {
                        out.insert(p.name.clone(), p);
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_desc() {
        let desc = "%NAME%\nfoo\n%VERSION%\n1.0-1\n%ARCH%\nx86_64\n%DEPENDS%\nbar\nbaz\n%DESC%\nA foo package\n";
        let p = parse_syncdb_desc(desc).unwrap();
        assert_eq!(p.name, "foo");
        assert_eq!(p.version, "1.0-1");
        assert_eq!(p.depends, vec!["bar", "baz"]);
        assert_eq!(p.description, "A foo package");
    }

    #[test]
    fn test_load_db_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("foo"), "%NAME%\nfoo\n%VERSION%\n1.0-1\n").unwrap();
        std::fs::write(dir.path().join("bad"), "not a desc").unwrap();
        let db = load_db_dir(dir.path()).unwrap();
        assert!(db.get("foo").is_some());
    }

    #[test]
    fn test_load_localdb() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("foo");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("desc"), "%NAME%\nfoo\n%VERSION%\n1.0-1\n").unwrap();
        let db = load_localdb(dir.path()).unwrap();
        assert_eq!(db.get("foo").unwrap().version, "1.0-1");
    }

    #[test]
    fn test_parse_pkginfo() {
        let info = "pkgname = foo\npkgver = 1.0-1\narch = x86_64\ndepend = bar\ndepend = baz\n";
        let p = parse_pkginfo(info);
        assert_eq!(p.name, "foo");
        assert_eq!(p.depends.len(), 2);
    }
}
