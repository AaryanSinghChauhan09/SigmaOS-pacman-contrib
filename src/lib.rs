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
pub mod error;
pub mod pkgdb;
pub mod search;
pub mod tree;

pub use cache::{CacheFile, CachePolicy, cleanup_plan, package_age_days};
pub use error::ContribError;
pub use pkgdb::{PackageEntry, RepoDb, parse_pkginfo, parse_syncdb_desc};
pub use search::{search_packages, SearchField};
pub use tree::{dep_tree, render_tree, reverse_deps, tree_packages};
