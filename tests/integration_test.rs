//! Integration tests for sigmaos-pacman-contrib.

use pacman_contrib::*;
use std::collections::BTreeMap;

fn sample_db() -> RepoDb {
    let mut db = RepoDb::default();
    let mut add = |name: &str, version: &str, deps: &[&str], desc: &str| {
        db.add(PackageEntry {
            name: name.into(),
            version: version.into(),
            description: desc.into(),
            depends: deps.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        });
    };
    add("base", "1.0-1", &[], "Arch base");
    add("linux", "6.1-1", &["base"], "Kernel");
    add("linux-headers", "6.1-1", &["linux"], "Headers");
    db
}

#[test]
fn test_pacsearch() {
    let hits = search_packages(&sample_db(), "kernel");
    assert!(hits.iter().any(|h| h.package.name == "linux"));
}

#[test]
fn test_pactree() {
    let tree = dep_tree(&sample_db(), "linux-headers", 0).unwrap();
    let pkgs = tree_packages(&tree);
    assert!(pkgs.contains("linux-headers") && pkgs.contains("linux") && pkgs.contains("base"));
    let s = render_tree(&tree);
    assert!(s.contains("linux"));
}

#[test]
fn test_reverse_deps() {
    let r = reverse_deps(&sample_db(), "linux");
    assert!(r.contains(&"linux-headers".to_string()));
}

#[test]
fn test_paccache() {
    let files = vec![
        CacheFile {
            path: "/c/foo-2.pkg.tar.zst".into(),
            name: "foo-2.0-1-x86_64.pkg.tar.zst".into(),
            mtime: 200,
            size: 100,
        },
        CacheFile {
            path: "/c/foo-1.pkg.tar.zst".into(),
            name: "foo-1.0-1-x86_64.pkg.tar.zst".into(),
            mtime: 100,
            size: 100,
        },
    ];
    let policy = CachePolicy {
        keep_versions: 1,
        keep_installed: false,
        remove_uninstalled: false,
    };
    let plan = cleanup_plan(&files, &policy, &BTreeMap::new());
    assert_eq!(plan.keep.len(), 1);
    assert_eq!(plan.delete.len(), 1);
}

#[test]
fn test_parse_desc_and_pkginfo() {
    let p = parse_syncdb_desc("%NAME%\nfoo\n%VERSION%\n1.0-1\n").unwrap();
    assert_eq!(p.name, "foo");
    let p2 = parse_pkginfo("pkgname = bar\npkgver = 2.0-1\n");
    assert_eq!(p2.name, "bar");
}
