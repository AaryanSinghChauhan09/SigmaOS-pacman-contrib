//! pacdiff — `.pacnew` / `.pacsave` / `.pacorig` detection and merge planning.
//!
//! When pacman installs a package that ships a config file the user has
//! modified, it preserves the new version as `<file>.pacnew` (and the old
//! version as `<file>.pacsave` on removal). `pacdiff` finds these leftovers
//! and produces a per-file diff/merge plan.

use std::path::{Path, PathBuf};

/// The kind of pacman config leftover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacSuffix {
    /// New version shipped by an upgraded package (`*.pacnew`).
    Pacnew,
    /// Old version kept after the owning package was removed (`*.pacsave`).
    Pacsave,
    /// Pre-transaction backup (`*.pacorig`).
    Pacorig,
}

impl PacSuffix {
    /// File suffix for this kind.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Pacnew => ".pacnew",
            Self::Pacsave => ".pacsave",
            Self::Pacorig => ".pacorig",
        }
    }
}

/// A detected pacman config leftover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacFile {
    /// Full path of the leftover file.
    pub path: PathBuf,
    /// The live config path the leftover belongs to.
    pub target: PathBuf,
    /// Which kind of leftover it is.
    pub kind: PacSuffix,
}

/// Classify a path as a pacman leftover, returning `(target, kind)`.
pub fn classify(path: &Path) -> Option<(PathBuf, PacSuffix)> {
    let name = path.file_name()?.to_str()?;
    for kind in [PacSuffix::Pacnew, PacSuffix::Pacsave, PacSuffix::Pacorig] {
        let suffix = kind.suffix();
        if let Some(stripped) = name.strip_suffix(suffix) {
            if stripped.is_empty() {
                return None;
            }
            let target = path.with_file_name(stripped);
            return Some((target, kind));
        }
    }
    None
}

/// Recursively find pacman leftover files under `dir`.
pub fn find_pac_files(dir: &Path) -> std::io::Result<Vec<PacFile>> {
    let mut out = Vec::new();
    collect(dir, &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn collect(dir: &Path, out: &mut Vec<PacFile>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ft = entry.file_type()?;
        if ft.is_dir() {
            // Skip VCS and cache dirs — pacdiff does not descend into them.
            let name = entry.file_name();
            let name = name.to_str().unwrap_or("");
            if matches!(name, ".git" | "node_modules" | "target" | "cache") {
                continue;
            }
            collect(&path, out)?;
        } else if ft.is_file() {
            if let Some((target, kind)) = classify(&path) {
                out.push(PacFile { path, target, kind });
            }
        }
    }
    Ok(())
}

/// One line of a computed difference between the live config and the
/// leftover version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffOp {
    /// Line present in both versions.
    Same(String),
    /// Line only in the leftover (new package) version.
    Added(String),
    /// Line only in the live config.
    Removed(String),
}

/// Compute a line-level diff between `current` (live config) and
/// `incoming` (the `.pacnew` content). Uses a simple LCS over lines;
/// suitable for config files which are small.
pub fn diff_lines(current: &str, incoming: &str) -> Vec<DiffOp> {
    let a: Vec<&str> = current.lines().collect();
    let b: Vec<&str> = incoming.lines().collect();
    let (n, m) = (a.len(), b.len());

    // LCS length table.
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut ops = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            ops.push(DiffOp::Same(a[i].to_string()));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            ops.push(DiffOp::Removed(a[i].to_string()));
            i += 1;
        } else {
            ops.push(DiffOp::Added(b[j].to_string()));
            j += 1;
        }
    }
    while i < n {
        ops.push(DiffOp::Removed(a[i].to_string()));
        i += 1;
    }
    while j < m {
        ops.push(DiffOp::Added(b[j].to_string()));
        j += 1;
    }
    ops
}

/// Per-file merge plan entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeAction {
    /// Live config identical to leftover — leftover can be deleted.
    Identical,
    /// Live config missing — leftover can replace it directly.
    InstallNew,
    /// Both exist and differ — needs a 3-way merge review.
    NeedsMerge {
        /// Lines added by the new package version.
        added: usize,
        /// Lines only in the live config.
        removed: usize,
    },
    /// Live config missing and no leftover content — nothing to do.
    NoTarget,
}

/// Decide what to do with one pacfile given the current target content.
pub fn merge_action(pac: &PacFile, current: Option<&str>, incoming: &str) -> MergeAction {
    match (current, pac.kind) {
        (None, PacSuffix::Pacsave) => MergeAction::NoTarget,
        (None, _) => MergeAction::InstallNew,
        (Some(cur), _) => {
            if cur == incoming {
                MergeAction::Identical
            } else {
                let ops = diff_lines(cur, incoming);
                let added = ops.iter().filter(|o| matches!(o, DiffOp::Added(_))).count();
                let removed = ops
                    .iter()
                    .filter(|o| matches!(o, DiffOp::Removed(_)))
                    .count();
                MergeAction::NeedsMerge { added, removed }
            }
        }
    }
}

/// Summary counts across a set of pacfiles.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PacSummary {
    /// Number of `.pacnew` files.
    pub pacnew: usize,
    /// Number of `.pacsave` files.
    pub pacsave: usize,
    /// Number of `.pacorig` files.
    pub pacorig: usize,
}

/// Summarize a list of pacfiles by kind.
pub fn summarize(files: &[PacFile]) -> PacSummary {
    let mut s = PacSummary::default();
    for f in files {
        match f.kind {
            PacSuffix::Pacnew => s.pacnew += 1,
            PacSuffix::Pacsave => s.pacsave += 1,
            PacSuffix::Pacorig => s.pacorig += 1,
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_suffixes() {
        let p = Path::new("/etc/foo.conf.pacnew");
        let (target, kind) = classify(p).unwrap();
        assert_eq!(target, Path::new("/etc/foo.conf"));
        assert_eq!(kind, PacSuffix::Pacnew);

        assert!(classify(Path::new("/etc/foo.conf")).is_none());
        assert!(classify(Path::new("/etc/.pacnew")).is_none());
    }

    #[test]
    fn test_find_pac_files() {
        let dir = tempfile::tempdir().unwrap();
        let etc = dir.path().join("etc");
        std::fs::create_dir_all(&etc).unwrap();
        std::fs::write(etc.join("a.conf.pacnew"), "new").unwrap();
        std::fs::write(etc.join("b.conf"), "live").unwrap();
        std::fs::create_dir_all(etc.join(".git")).unwrap();
        std::fs::write(etc.join(".git/c.conf.pacnew"), "skip").unwrap();

        let files = find_pac_files(dir.path()).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].target, etc.join("a.conf"));
        assert_eq!(files[0].kind, PacSuffix::Pacnew);
    }

    #[test]
    fn test_diff_lines() {
        let ops = diff_lines("a\nb\nc\n", "a\nx\nc\n");
        assert_eq!(
            ops,
            vec![
                DiffOp::Same("a".into()),
                DiffOp::Removed("b".into()),
                DiffOp::Added("x".into()),
                DiffOp::Same("c".into()),
            ]
        );
    }

    #[test]
    fn test_merge_action() {
        let pac = PacFile {
            path: PathBuf::from("/etc/a.conf.pacnew"),
            target: PathBuf::from("/etc/a.conf"),
            kind: PacSuffix::Pacnew,
        };
        assert_eq!(merge_action(&pac, None, "x"), MergeAction::InstallNew);
        assert_eq!(merge_action(&pac, Some("x"), "x"), MergeAction::Identical);
        match merge_action(&pac, Some("a\n"), "b\n") {
            MergeAction::NeedsMerge { added, removed } => {
                assert_eq!(added, 1);
                assert_eq!(removed, 1);
            }
            other => panic!("expected NeedsMerge, got {other:?}"),
        }
    }

    #[test]
    fn test_summarize() {
        let files = vec![
            PacFile {
                path: PathBuf::from("a.pacnew"),
                target: PathBuf::from("a"),
                kind: PacSuffix::Pacnew,
            },
            PacFile {
                path: PathBuf::from("b.pacsave"),
                target: PathBuf::from("b"),
                kind: PacSuffix::Pacsave,
            },
            PacFile {
                path: PathBuf::from("c.pacnew"),
                target: PathBuf::from("c"),
                kind: PacSuffix::Pacnew,
            },
        ];
        let s = summarize(&files);
        assert_eq!((s.pacnew, s.pacsave, s.pacorig), (2, 1, 0));
    }
}
