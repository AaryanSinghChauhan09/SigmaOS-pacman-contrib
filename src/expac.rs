//! expac — extended pacman database queries.
//!
//! `expac` prints selected fields of packages matching a pattern, using
//! `%`-prefixed field codes (`%n` name, `%v` version, `%d` description…).
//! This module implements field expansion over a [`RepoDb`] plus a
//! simplified pattern matcher (case-insensitive substring/`|` alternation).

use crate::pkgdb::{PackageEntry, RepoDb};

/// Extract a `%`-field's value from a package entry.
///
/// Supported codes (subset of upstream expac):
/// `%n` name, `%v` full version, `%V` pkgver, `%R` pkgrel, `%E` epoch,
/// `%a` arch, `%d` description, `%D` depends, `%o` optdepends,
/// `%l` licenses, `%u` url, `%p` packager.
///
/// `%%` emits a literal `%`. Unknown codes emit the code unchanged.
pub fn field_value(p: &PackageEntry, code: char) -> String {
    match code {
        'n' => p.name.clone(),
        'v' => p.version.clone(),
        'V' => pkgver(&p.version),
        'R' => pkgrel(&p.version),
        'E' => epoch(&p.version).to_string(),
        'a' => p.arch.clone(),
        'd' => p.description.clone(),
        'D' => p.depends.join(" "),
        'o' => p.optdepends.join(" "),
        'l' => p.licenses.join(" "),
        'u' => p.url.clone(),
        'p' => p.packager.clone(),
        '%' => "%".to_string(),
        other => format!("%{other}"),
    }
}

fn epoch(version: &str) -> u64 {
    version
        .split_once(':')
        .and_then(|(e, _)| e.parse().ok())
        .unwrap_or(0)
}

fn strip_epoch(version: &str) -> &str {
    version.split_once(':').map(|(_, r)| r).unwrap_or(version)
}

fn pkgver(version: &str) -> String {
    let v = strip_epoch(version);
    v.rsplit_once('-').map(|(a, _)| a).unwrap_or(v).to_string()
}

fn pkgrel(version: &str) -> String {
    let v = strip_epoch(version);
    v.rsplit_once('-').map(|(_, b)| b).unwrap_or("").to_string()
}

/// Expand a `%`-format string against `p`.
pub fn expand(format: &str, p: &PackageEntry) -> String {
    let mut out = String::with_capacity(format.len());
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some(code) => out.push_str(&field_value(p, code)),
                None => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Simplified pattern match: case-insensitive substring match where `|`
/// separates alternatives. An empty pattern matches everything.
pub fn matches_pattern(text: &str, pattern: &str) -> bool {
    let t = text.to_lowercase();
    pattern
        .split('|')
        .map(|alt| alt.trim().to_lowercase())
        .any(|alt| alt.is_empty() || t.contains(&alt))
}

/// Find packages whose name or description matches `pattern`, returning
/// them sorted by name (deterministic).
pub fn query<'a>(db: &'a RepoDb, pattern: &str) -> Vec<&'a PackageEntry> {
    let mut out: Vec<&PackageEntry> = db
        .packages
        .values()
        .flatten()
        .filter(|p| matches_pattern(&p.name, pattern) || matches_pattern(&p.description, pattern))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Render `pattern` + `format` like `expac -Ss 'pat' '%n %v'`: returns
/// one output line per matching package.
pub fn run(db: &RepoDb, pattern: &str, format: &str) -> Vec<String> {
    query(db, pattern)
        .into_iter()
        .map(|p| expand(format, p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(name: &str, version: &str) -> PackageEntry {
        PackageEntry {
            name: name.into(),
            version: version.into(),
            arch: "x86_64".into(),
            description: format!("The {name} package"),
            depends: vec!["glibc".into()],
            licenses: vec!["GPL".into()],
            url: format!("https://example.com/{name}"),
            packager: "SigmaOS".into(),
            ..Default::default()
        }
    }

    #[test]
    fn test_field_value() {
        let p = pkg("foo", "1:2.0-3");
        assert_eq!(field_value(&p, 'n'), "foo");
        assert_eq!(field_value(&p, 'v'), "1:2.0-3");
        assert_eq!(field_value(&p, 'V'), "2.0");
        assert_eq!(field_value(&p, 'R'), "3");
        assert_eq!(field_value(&p, 'E'), "1");
        assert_eq!(field_value(&p, 'D'), "glibc");
        assert_eq!(field_value(&p, '%'), "%");
    }

    #[test]
    fn test_expand_format() {
        let mut db = RepoDb::default();
        db.add(pkg("foo", "1.0-1"));
        db.add(pkg("bar", "2.0-1"));
        let lines = run(&db, "ba|foo", "%n=%v");
        assert_eq!(
            lines,
            vec!["bar=2.0-1".to_string(), "foo=1.0-1".to_string()]
        );
    }

    #[test]
    fn test_expand_literal_percent() {
        let p = pkg("foo", "1.0-1");
        assert_eq!(expand("100%% %n", &p), "100% foo");
    }

    #[test]
    fn test_query_description_match() {
        let mut db = RepoDb::default();
        db.add(pkg("foo", "1.0-1"));
        db.add(PackageEntry {
            name: "zzz".into(),
            version: "1.0-1".into(),
            description: "unrelated tool".into(),
            ..Default::default()
        });
        let hits = query(&db, "foo package");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "foo");
    }

    #[test]
    fn test_matches_pattern() {
        assert!(matches_pattern("Firefox", "fire"));
        assert!(matches_pattern("firefox", "fox|chrom"));
        assert!(!matches_pattern("firefox", "chrom|edge"));
        assert!(matches_pattern("anything", ""));
    }
}
