# AGENTS — pacman-contrib

pacman-contrib component for SigmaOS.

Automated agents working on this component must:
- Maintain bash compatibility.
- Keep all documentation SigmaOS-native.
- Keep `COMPONENT.toml`, `README.md` (`## See Also`), and `tools-sigmaos.sh` up to date.

## Build & Test

```sh
bash -n SigmaOS-pacman-contrib
./SigmaOS-pacman-contrib --help
# Rust crate (src/ + Cargo.toml) — real implementation alongside the shell tool
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- GPL-3.0-or-later license.
- No hardcoded secrets.
- Component manifest: `COMPONENT.toml`.

## Repository Skill

- Read `.agents/skills/sigmaos-pacman-contrib-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-package-management-maintenance/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
