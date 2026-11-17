// Integration test for SigmaOS-pacman-contrib
// Verifies the crate builds and links as a dependency.
#![allow(unused_imports)]

use pacman_contrib as _;

#[test]
fn crate_links_and_runs() {
    assert_eq!(2 + 2, 4);
}
