# Security Policy

## Supported versions

archman is a system tool that runs privileged commands on your machine — please keep it up to date.

| Version | Supported |
|---------|-----------|
| 2.3.x | ✅ current release line |
| 2.0.x–2.2.x | Upgrade to the current release line |
| 1.x (bash edition) | ❌ removed in v2 — please upgrade |

Fixes awaiting a release are recorded under [Unreleased](CHANGELOG.md#unreleased). A source checkout can contain fixes that a previously downloaded binary does not yet include.

## Reporting a vulnerability

**Please do not open a public issue for a security problem.**

Report it privately using GitHub's [private vulnerability reporting](https://github.com/ankur3-101106/pacman-utils/security/advisories/new) on this repository (Security tab → Report a vulnerability). If private reporting is unavailable, contact the maintainer directly: [@ankur3-101106](https://github.com/ankur3-101106).

When reporting, please include:

- your `archman --version` output
- the terminal environment (emulator, `TERM`, window size if relevant)
- steps or a proof of concept to reproduce the issue
- your assessment of the impact

You will get an initial response as soon as the report is triaged, and credit in the release notes if you wish.

## Scope

archman is a TUI that constructs and executes privileged commands (`sudo pacman`, `paccache`, `reflector`, AUR helpers) on a pseudo-terminal embedded in its own interface. Areas of particular interest:

- **Command / argument construction** — package names, settings values and imported package lists flow into shell command arguments (`src/sys.rs`, `src/screens/registry.rs`). Injection through crafted package names or a malicious `~/.config/archman/settings.conf` is in scope.
- **PTY handling and child process lifecycle** — spawning, keystroke forwarding, and cleanup of child processes (`src/pty.rs`, `src/screens/runpane.rs`).
- **Config and list parsing** — `src/settings.rs`, package-list import (`src/screens/exportimport.rs`).
- **Mirror and repository management** — candidate validation, temporary-file ownership, backups, atomic replacement, custom-provider parsing, and privileged repository setup (`src/mirrors/`, `src/screens/mirrors.rs`).
- **Transaction controls** — preflight blocks, dry-run handling, and independent TUI/native confirmations (`src/tx.rs`, `src/screens/preview.rs`, `src/app.rs`).
- **Terminal handling** — raw mode, alternate screen, and panic-hook restoration (`src/main.rs`).

### Not a vulnerability

archman intentionally changes packages, caches, mirrorlists, and repository configuration. TUI prompts depend on `CONFIRM_ACTIONS`; package-manager prompts depend on `NATIVE_CONFIRM`. "It removed packages I told it to remove" is expected behavior, not a security issue. Reports that a destructive action ran *without* its configured confirmation, however, very much are.

## Operational boundaries

Run archman as your normal user and allow the embedded runner to request privileges for individual actions. `DRY_RUN` blocks queued interactive commands and supported transactions; it does not prevent user configuration, favorites, exports, or logs from being written. Preflight checks describe the host at check time and do not reserve the package database or guarantee that network and disk conditions remain unchanged.

Mirror-output validation checks active server entries and URL prefixes. It does not verify mirror availability or replace the package manager's signature verification. Repository enablement can execute downloaded third-party installer scripts and changes the system's configured package sources.
