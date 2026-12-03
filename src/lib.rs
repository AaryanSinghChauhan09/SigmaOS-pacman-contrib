//! SigmaOS pacman-contrib component.
//!
//! Rust implementation of `archlinux/pacman-contrib`: the collection of
//! pacman helper utilities (pacsearch, pactree, paccache, pacdiff,
//! checkupdates, rankmirrors, updpkgsums, ...).
//!
//! This port implements the algorithmic cores: syncdb search, dependency
//! tree traversal, package-cache cleanup policy, and update checking —
//! the logic upstream's shell/Perl/Python scripts implement.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod cache;
pub mod checkpkg;
pub mod checkupdates;
pub mod error;
pub mod expac;
pub mod mirrorlist;
pub mod namcap;
pub mod pacdiff;
pub mod pkgdb;
pub mod rankmirrors;
pub mod search;
pub mod siglevel;
pub mod tree;
pub mod updpkgsums;

pub use cache::{cleanup_plan, package_age_days, CacheFile, CachePolicy};
pub use checkpkg::{check_package, summarize, Finding, PkgFile, PkgMeta, Severity};
pub use checkupdates::{check_updates, render_updates, vercmp, PendingUpdate};
pub use error::ContribError;
pub use expac::{expand, field_value, matches_pattern, query as expac_query, run as expac_run};
pub use namcap::{
    check_package as namcap_check, summarize as namcap_summarize, valid_dep, valid_pkgname,
    valid_pkgver, Finding as NamcapFinding, PackageFiles, Severity as NamcapSeverity,
};
pub use pacdiff::{
    classify, diff_lines, find_pac_files, merge_action, summarize as pacdiff_summary, DiffOp,
    MergeAction, PacFile, PacSuffix, PacSummary,
};
pub use pkgdb::{
    load_db_dir, load_localdb, parse_pkginfo, parse_syncdb_desc, PackageEntry, RepoDb,
};
pub use rankmirrors::{
    parse_mirrorlist, rank, rank_by_probing, render_ranked, Mirror, RankedMirror,
};
pub use search::{format_hit, search_packages, SearchField};
pub use siglevel::{
    parse_siglevel, render_siglevels, resolve_siglevels, siglevel_from_conf, SigLevel,
    SigLevelError, SigLevels,
};
pub use tree::{dep_tree, render_tree, reverse_deps, tree_packages};
pub use updpkgsums::{digest_all, digest_file, to_sums_file, to_sums_line, FileDigest};
