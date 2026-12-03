//! `checkupdates` — list packages with newer versions in the sync databases.
//!
//! Compares the local package database (`/var/lib/pacman/local`) against
//! sync databases and reports every installed package whose sync version
//! is newer, mirroring `checkupdates` from pacman-contrib.

use crate::pkgdb::{PackageEntry, RepoDb};
use std::collections::BTreeMap;

/// `epoch:pkgver-pkgrel` split into comparable parts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ver {
    epoch: u64,
    pkgver: String,
    pkgrel: String,
}

fn parse_ver(v: &str) -> Ver {
    let (epoch, rest) = match v.split_once(':') {
        Some((e, r)) => (e.parse().unwrap_or(0), r),
        None => (0, v),
    };
    let (pkgver, pkgrel) = match rest.rsplit_once('-') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (rest.to_string(), String::new()),
    };
    Ver {
        epoch,
        pkgver,
        pkgrel,
    }
}

/// Compare two `epoch:pkgver-pkgrel` version strings.
///
/// Returns negative/zero/positive like `vercmp`. Implements the Arch
/// versioning rules: epoch first, then alphanumeric `pkgver` compared
/// segment-by-segment (numeric runs numerically, tilde sorts before
/// everything, letters after numbers within a segment), then `pkgrel`.
pub fn vercmp(a: &str, b: &str) -> std::cmp::Ordering {
    let va = parse_ver(a);
    let vb = parse_ver(b);
    use std::cmp::Ordering::*;
    if va.epoch != vb.epoch {
        return va.epoch.cmp(&vb.epoch);
    }
    let c = vercmp_str(&va.pkgver, &vb.pkgver);
    if c != Equal {
        return c;
    }
    vercmp_str(&va.pkgrel, &vb.pkgrel)
}

fn vercmp_str(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    let (mut i, mut j) = (0usize, 0usize);
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    while i < ab.len() && j < bb.len() {
        // '~' sorts before everything, including end-of-string.
        if ab[i] == b'~' {
            return Less;
        }
        if bb[j] == b'~' {
            return Greater;
        }
        let ac = ab[i].is_ascii_digit();
        let bc = bb[j].is_ascii_digit();
        if ac && bc {
            // Compare numeric runs without leading-zero surprises.
            let (mut si, mut sj) = (i, j);
            while si < ab.len() && ab[si].is_ascii_digit() {
                si += 1;
            }
            while sj < bb.len() && bb[sj].is_ascii_digit() {
                sj += 1;
            }
            let na = a[i..si].trim_start_matches('0');
            let nb = b[j..sj].trim_start_matches('0');
            let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if ord != Equal {
                return ord;
            }
            i = si;
            j = sj;
            continue;
        }
        let ord = ab[i].cmp(&bb[j]);
        if ord != Equal {
            return ord;
        }
        i += 1;
        j += 1;
    }
    // Remaining '~' handling: a trailing '~' is less than end-of-string.
    if i < ab.len() {
        return if ab[i] == b'~' { Less } else { Greater };
    }
    if j < bb.len() {
        return if bb[j] == b'~' { Greater } else { Less };
    }
    Equal
}

/// A package with pending updates, keyed by name.
#[derive(Debug, Clone)]
pub struct PendingUpdate {
    /// Package name.
    pub name: String,
    /// Local version.
    pub local_version: String,
    /// Newest sync version found.
    pub sync_version: String,
    /// Repository providing the newest version.
    pub repo: Option<String>,
}

/// Compare a localdb against one or more sync DBs.
///
/// `sync_dbs` maps repo name → parsed sync database. Returns updates
/// sorted by package name (deterministic).
pub fn check_updates(
    local: &BTreeMap<String, PackageEntry>,
    sync_dbs: &BTreeMap<String, RepoDb>,
) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for (name, local_pkg) in local {
        let mut best: Option<(String, Option<String>)> = None;
        for (repo, db) in sync_dbs {
            if let Some(entries) = db.get(name) {
                for e in entries {
                    let better = match &best {
                        None => {
                            vercmp(&e.version, &local_pkg.version) == std::cmp::Ordering::Greater
                        }
                        Some((bv, _)) => vercmp(&e.version, bv) == std::cmp::Ordering::Greater,
                    };
                    if better {
                        best = Some((e.version.clone(), Some(repo.clone())));
                    }
                }
            }
        }
        if let Some((sync_version, repo)) = best {
            out.push(PendingUpdate {
                name: name.clone(),
                local_version: local_pkg.version.clone(),
                sync_version,
                repo,
            });
        }
    }
    out
}

/// Render updates as `name local -> sync` lines (checkupdates style).
pub fn render_updates(updates: &[PendingUpdate]) -> String {
    let mut s = String::new();
    for u in updates {
        s.push_str(&format!(
            "{} {} -> {}\n",
            u.name, u.local_version, u.sync_version
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pkgdb::RepoDb;
    use std::cmp::Ordering::*;

    #[test]
    fn test_vercmp_basics() {
        assert_eq!(vercmp("1.0-1", "1.0-1"), Equal);
        assert_eq!(vercmp("1.0-1", "1.0-2"), Less);
        assert_eq!(vercmp("1.0-2", "1.0-1"), Greater);
        assert_eq!(vercmp("1.0-1", "1.1-1"), Less);
        assert_eq!(vercmp("2:1.0-1", "1:9.9-9"), Greater);
        assert_eq!(vercmp("1.0~rc1-1", "1.0-1"), Less);
        assert_eq!(vercmp("1.0a-1", "1.0-1"), Greater);
        assert_eq!(vercmp("1.10-1", "1.9-1"), Greater);
    }

    #[test]
    fn test_check_updates_finds_newer() {
        let mut local = BTreeMap::new();
        local.insert(
            "foo".to_string(),
            PackageEntry {
                name: "foo".into(),
                version: "1.0-1".into(),
                ..Default::default()
            },
        );
        local.insert(
            "bar".to_string(),
            PackageEntry {
                name: "bar".into(),
                version: "2.0-1".into(),
                ..Default::default()
            },
        );

        let mut core = RepoDb::default();
        core.add(PackageEntry {
            name: "foo".into(),
            version: "1.1-1".into(),
            ..Default::default()
        });
        core.add(PackageEntry {
            name: "bar".into(),
            version: "1.0-1".into(),
            ..Default::default()
        });
        core.add(PackageEntry {
            name: "baz".into(),
            version: "3.0-1".into(),
            ..Default::default()
        });

        let mut sync = BTreeMap::new();
        sync.insert("core".to_string(), core);

        let ups = check_updates(&local, &sync);
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0].name, "foo");
        assert_eq!(ups[0].sync_version, "1.1-1");
        assert_eq!(ups[0].repo.as_deref(), Some("core"));
    }

    #[test]
    fn test_check_updates_picks_newest_across_repos() {
        let mut local = BTreeMap::new();
        local.insert(
            "foo".to_string(),
            PackageEntry {
                name: "foo".into(),
                version: "1.0-1".into(),
                ..Default::default()
            },
        );
        let mut a = RepoDb::default();
        a.add(PackageEntry {
            name: "foo".into(),
            version: "1.1-1".into(),
            ..Default::default()
        });
        let mut b = RepoDb::default();
        b.add(PackageEntry {
            name: "foo".into(),
            version: "1.2-1".into(),
            ..Default::default()
        });
        let mut sync = BTreeMap::new();
        sync.insert("a".to_string(), a);
        sync.insert("b".to_string(), b);

        let ups = check_updates(&local, &sync);
        assert_eq!(ups[0].sync_version, "1.2-1");
    }

    #[test]
    fn test_render_updates() {
        let ups = vec![PendingUpdate {
            name: "foo".into(),
            local_version: "1.0-1".into(),
            sync_version: "1.1-1".into(),
            repo: None,
        }];
        assert_eq!(render_updates(&ups), "foo 1.0-1 -> 1.1-1\n");
    }
}
