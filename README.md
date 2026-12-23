# SigmaOS-pacman-contrib

pacman-contrib utilities for SigmaOS, inspired by Arch Linux `pacman-contrib`.

## Overview

`sigmaos-pacman-contrib` provides additional utilities that extend pacman's functionality. It includes tools for package analysis, database management, and file operations.

## Features

- **Package analysis**: Analyze package contents and dependencies
- **Database utilities**: Query and manage pacman databases
- **File operations**: Extract, list, and verify package contents
- **Integration**: Works with SigmaOS package management tools

## Installation

```bash
./tools-sigmaos.sh install
```

## Commands

`sigmaos-pacman-contrib` — Pacman additional tools.

- `checkupdates/upgradepkg/upgradeslowdown`

## What's next

- Declared next milestone: Integration with sigmaos-pm dispatcher
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers
- [SigmaOS-pacman](https://github.com/AaryanSinghChauhan09/SigmaOS-pacman) — Universal Pacman wrapper for SigmaOS. Delegates to the system's pacman while tracking installs in the SigmaOS solver DB. Supports install, remove, and search actions. Generates /etc/pacman.d/sigmaos.conf with core/extra mirrors if needed.
