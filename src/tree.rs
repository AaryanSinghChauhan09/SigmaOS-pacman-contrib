//! pactree — dependency tree traversal.
//!
//! Upstream pactree walks pacman deps recursively printing a tree.
//! This port builds the tree structure: node = package, children =
//! resolved dependencies, with cycle detection and provides handling.

use std::collections::BTreeSet;

use crate::pkgdb::{PackageEntry, RepoDb};

/// A node in the dependency tree.
#[derive(Debug, Clone)]
pub struct DepNode {
    /// Package name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Resolved children.
    pub children: Vec<DepNode>,
    /// Whether this node was already visited (cycle marker).
    pub repeated: bool,
}

/// Dependency spec: `name`, `name>=ver`, `name=ver`, `libfoo.so` (soname).
#[derive(Debug, Clone)]
pub struct DepSpec {
    /// Package name (or soname).
    pub name: String,
    /// Optional version constraint (`>=`, `<=`, `=`, none).
    pub op: Option<String>,
    /// Constraint version.
    pub version: Option<String>,
}

/// Parse a dependency spec string.
pub fn parse_dep(spec: &str) -> DepSpec {
    // Strip epoch/version constraints: name[<>=]version
    for op in [">=", "<=", "=", ">", "<"] {
        if let Some(pos) = spec.find(op) {
            return DepSpec {
                name: spec[..pos].to_string(),
                op: Some(op.to_string()),
                version: Some(spec[pos + op.len()..].to_string()),
            };
        }
    }
    DepSpec {
        name: spec.to_string(),
        op: None,
        version: None,
    }
}

/// Resolve a dep spec to a package in the db.
///
/// Order: exact name+version → name → provides → soname-in-provides.
pub fn resolve_dep<'a>(spec: &DepSpec, db: &'a RepoDb) -> Option<&'a PackageEntry> {
    if let Some(entries) = db.get(&spec.name) {
        if let Some(v) = &spec.version {
            // Try version match.
            for e in entries {
                if e.version == *v || e.version.ends_with(&format!("-{v}")) {
                    return Some(e);
                }
            }
        }
        return entries.first();
    }
    // Search provides across all packages.
    for entries in db.packages.values() {
        for e in entries {
            for prov in &e.provides {
                let pspec = parse_dep(prov);
                if pspec.name == spec.name {
                    return Some(e);
                }
            }
        }
    }
    None
}

/// Build dependency tree for `root` up to `depth` levels.
///
/// `depth=0` means unlimited. Cycle-safe via visited set per path.
pub fn dep_tree(db: &RepoDb, root: &str, depth: usize) -> Result<DepNode, crate::ContribError> {
    let mut visited = BTreeSet::new();
    build_node(db, root, depth, &mut visited)
}

fn build_node(
    db: &RepoDb,
    name: &str,
    depth: usize,
    visited: &mut BTreeSet<String>,
) -> Result<DepNode, crate::ContribError> {
    let entries = db
        .get(name)
        .ok_or_else(|| crate::ContribError::NotFound(name.to_string()))?;
    let pkg = entries.first().unwrap();
    let key = format!("{}-{}", pkg.name, pkg.version);
    if visited.contains(&key) {
        return Ok(DepNode {
            name: pkg.name.clone(),
            version: pkg.version.clone(),
            children: Vec::new(),
            repeated: true,
        });
    }
    visited.insert(key.clone());
    let mut children = Vec::new();
    if depth != 1 {
        for dep_str in &pkg.depends {
            let spec = parse_dep(dep_str);
            if let Some(dep_pkg) = resolve_dep(&spec, db) {
                let child = build_node(db, &dep_pkg.name, depth.saturating_sub(1), visited)?;
                children.push(child);
            }
        }
    }
    visited.remove(&key);
    Ok(DepNode {
        name: pkg.name.clone(),
        version: pkg.version.clone(),
        children,
        repeated: false,
    })
}

/// Reverse dependencies: which packages depend on `name`.
pub fn reverse_deps(db: &RepoDb, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for entries in db.packages.values() {
        for e in entries {
            for dep in &e.depends {
                let spec = parse_dep(dep);
                if spec.name == name {
                    out.push(e.name.clone());
                    break;
                }
            }
            // Also check provides match.
            for prov in &e.provides {
                let spec = parse_dep(prov);
                if spec.name == name {
                    out.push(e.name.clone());
                    break;
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Render tree as indented text (pactree style).
pub fn render_tree(node: &DepNode) -> String {
    let mut out = String::new();
    render_node(node, "", true, &mut out);
    out
}

fn render_node(node: &DepNode, prefix: &str, last: bool, out: &mut String) {
    out.push_str(prefix);
    out.push_str(if last { "└─ " } else { "├─ " });
    out.push_str(&format!("{} {}\n", node.name, node.version));
    if node.repeated {
        out.push_str(&format!("{}   (already listed)\n", prefix));
        return;
    }
    let child_prefix = format!("{}{}   ", prefix, if last { " " } else { "│" });
    for (i, child) in node.children.iter().enumerate() {
        render_node(child, &child_prefix, i == node.children.len() - 1, out);
    }
}

/// Collect all unique package names in a dep tree.
pub fn tree_packages(node: &DepNode) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    collect(node, &mut set);
    set
}

fn collect(node: &DepNode, set: &mut BTreeSet<String>) {
    set.insert(node.name.clone());
    for c in &node.children {
        collect(c, set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pkgdb::PackageEntry;

    fn db() -> RepoDb {
        let mut db = RepoDb::default();
        let mut add = |name: &str, deps: &[&str]| {
            db.add(PackageEntry {
                name: name.into(),
                version: "1.0-1".into(),
                depends: deps.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            });
        };
        add("a", &["b", "c"]);
        add("b", &["d"]);
        add("c", &["d"]);
        add("d", &[]);
        add("e", &["a"]);
        db
    }

    #[test]
    fn test_dep_tree() {
        let tree = dep_tree(&db(), "a", 0).unwrap();
        assert_eq!(tree.name, "a");
        assert_eq!(tree.children.len(), 2);
        let pkgs = tree_packages(&tree);
        assert!(pkgs.contains("a") && pkgs.contains("d"));
    }

    #[test]
    fn test_reverse_deps() {
        let rdeps = reverse_deps(&db(), "d");
        assert!(rdeps.contains(&"b".to_string()));
        assert!(rdeps.contains(&"c".to_string()));
    }

    #[test]
    fn test_parse_dep() {
        let s = parse_dep("foo>=1.2");
        assert_eq!(s.name, "foo");
        assert_eq!(s.op.as_deref(), Some(">="));
        assert_eq!(s.version.as_deref(), Some("1.2"));
    }

    #[test]
    fn test_render() {
        let tree = dep_tree(&db(), "b", 0).unwrap();
        let s = render_tree(&tree);
        assert!(s.contains("b 1.0-1"));
        assert!(s.contains("d 1.0-1"));
    }
}
