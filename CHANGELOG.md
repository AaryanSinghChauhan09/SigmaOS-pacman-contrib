# Changelog

## Unreleased

### Added

- 'mirrorlist' command — pacman-mirrorlist equivalent (2026-12-03, `ff0b0b3`)
- wire verify/orphans/missingdeps to sigmaos-pacman (2026-12-03, `f3ba9ad`)
- siglevel module + subcommand (pacman-contrib parity) (2026-12-03, `2e43811`)
- vercmp subcommand (2026-12-03, `73b2889`)
- add rankmirrors — mirrorlist parsing + latency ranking (2026-12-03, `bcfbdae`)
- real CLI for pacman-contrib + db loaders (2026-12-03, `c02d3ee`)
- add namcap module — package sanity checks (2026-12-03, `5219b51`)
- add expac module — %-field expansion and db queries (2026-12-03, `3917053`)
- add checkupdates module with Arch vercmp (2026-12-03, `51e57fb`)
- add pacdiff and updpkgsums modules (2026-12-03, `ac48ccd`)
- checkpkg-style package linting + warning cleanup (2026-12-03, `a9fa560`)
- Add CONTRIBUTING.md (2026-12-02, `14b42d3`)
- Add SECURITY.md (2026-12-02, `7666049`)
- Add docs directory (2026-12-02, `cc7ce7d`)
- Add CHANGELOG.md (2026-12-02, `13eee5f`)

### Fixed

- Fix COMPONENT.toml to standard format (2026-11-29, `bc12d26`)
- replace phantom Component boilerplate in main.rs with compiling entry (2026-11-17, `e35d7ce`)

### Changed

- tools-sigmaos.sh: replace stub with working interconnect tool (2026-12-08, `d938f44`)
- Align Cargo.toml license with GPL-3.0-or-later LICENSE (2026-12-02, `f9beca9`)
- Ignore cargo target directory (2026-12-01, `d96b1e4`)
- Rewrite pacman-contrib with working subcommands (2026-11-29, `e6df6fa`)
- Improve README with detailed documentation (2026-11-29, `b2ee61c`)
- Initial commit: pacman-contrib component (2026-11-29, `897750b`)
- Update wiki: Standardize format with AAA pattern, principles, architecture (2026-11-22, `7f471ac`)
- Remove wiki staging files (docs live in GitHub Wiki) (2026-11-21, `1a640cc`)
- Initial wiki content for SigmaOS-SigmaOS-pacman-contrib component (2026-11-20, `0124ee0`)
- Initial wiki content for SigmaOS-SigmaOS-pacman-contrib component (2026-11-20, `7e89c84`)
- Remove build artifacts and ignore target dir (2026-11-16, `4808513`)
