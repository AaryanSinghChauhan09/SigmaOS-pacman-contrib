//! pacsearch — search syncdb/localdb packages.

use crate::pkgdb::{PackageEntry, RepoDb};

/// Search field to match against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchField {
    /// Name (default).
    Name,
    /// Description.
    Description,
    /// Any field.
    Any,
}

/// A search hit: package + matched field.
#[derive(Debug, Clone)]
pub struct SearchHit {
    /// Package entry.
    pub package: PackageEntry,
    /// Which field matched.
    pub matched_on: SearchField,
    /// Score (higher = better; name prefix > name substring > desc).
    pub score: u32,
}

/// Search a RepoDb for packages matching `query`.
pub fn search_packages(db: &RepoDb, query: &str) -> Vec<SearchHit> {
    let q = query.to_lowercase();
    let mut hits = Vec::new();
    for entries in db.packages.values() {
        for p in entries {
            let name = p.name.to_lowercase();
            let desc = p.description.to_lowercase();
            let (matched, score) = if name == q {
                (SearchField::Name, 100)
            } else if name.starts_with(&q) {
                (SearchField::Name, 80)
            } else if name.contains(&q) {
                (SearchField::Name, 60)
            } else if desc.contains(&q) {
                (SearchField::Description, 40)
            } else {
                continue;
            };
            hits.push(SearchHit {
                package: p.clone(),
                matched_on: matched,
                score,
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(a.package.name.cmp(&b.package.name))
    });
    hits
}

/// Format a search hit like pacsearch output:
/// `extra/foo 1.0-1 (desc)`.
pub fn format_hit(hit: &SearchHit, repo: &str) -> String {
    format!(
        "{}/{} {} ({})",
        repo, hit.package.name, hit.package.version, hit.package.description
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pkgdb::PackageEntry;

    fn db() -> RepoDb {
        let mut db = RepoDb::default();
        for (name, desc) in [
            ("firefox", "Web browser"),
            ("firefox-developer-edition", "Dev edition"),
            ("librewolf", "Firefox fork"),
        ] {
            db.add(PackageEntry {
                name: name.into(),
                version: "1.0-1".into(),
                description: desc.into(),
                ..Default::default()
            });
        }
        db
    }

    #[test]
    fn test_name_search() {
        let hits = search_packages(&db(), "firefox");
        assert!(!hits.is_empty());
        // Exact match ranks first.
        assert_eq!(hits[0].package.name, "firefox");
    }

    #[test]
    fn test_desc_search() {
        let hits = search_packages(&db(), "browser");
        assert!(hits.iter().any(|h| h.package.name == "firefox"));
    }

    #[test]
    fn test_format() {
        let hits = search_packages(&db(), "firefox");
        let s = format_hit(&hits[0], "extra");
        assert!(s.contains("extra/firefox"));
    }
}
