# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.4.0] - 2026-12-23

### Added
- Add a centered file-picker overlay for Install from File with background discovery and `fzf --filter` matching; preserve literal paths and retain manual entry with **m**.
- **Install from File** in Packages: install AppImages for the current user with an optional desktop launcher, or native Arch package files through `pacman -U`.
- Local file validation, background inspection, transaction previews, confirmation controls, and dry-run support. Generic archives and source builds remain unsupported.

### Documentation
- Align the README, developer guidance, and security policy with current source behavior; add configuration examples, installation/update/removal details, and explicit mirror-workflow limitations.
- Add v2.4.0 dashboard and file-picker screenshots; keep the historical screenshot for reference.

### Fixed
- Keep the file picker inside the TUI and responsive during scans; show empty results and errors instead of silently exiting, and support symlinked download directories without loops.
- Build the installer with locked dependencies and an explicit target directory, preserve existing installations on copy failure, and skip installation when no confirmation can be read.
- Honor native confirmation settings in embedded installers and preserve Homebrew user configuration when uninstallation fails or is cancelled; add installer regression tests to CI.
- Deliver command completion callbacks even when result feedback is attached, and retain the originating screen during embedded commands.
- Route dashboard upgrades, database refreshes, and cache cleaning through transaction previews; enforce dry-run mode at command queueing and launch.
- Generate mirror candidates in private temporary workspaces and apply rankings and backup restores through atomic replacement with destination metadata and required safety backups.
- Refuse native ranking backends that cannot produce a separate preview candidate.
- Prepare transaction checks and previews in background jobs; run backup privilege prompts through the embedded runner.
- Make runner color assertions respect `NO_COLOR`.

## [2.3.0] - 2026-10-31

### Added
- **Provider-Aware Multi-Distribution Mirror Manager**:
  - Replaced single-mirrorlist assumptions with a modular, multi-distribution provider architecture.
  - **Initial 12 Built-in Providers**: Arch Linux (`arch`), CachyOS (`cachyos`), Arch4edu (`arch4edu`), Arch Linux ARM (`archarm`), ArcoLinux (`arcolinux`), Artix Linux (`artix`), BlackArch (`blackarch`), Chaotic-AUR (`chaotic-aur`), Arch Linux CN (`archlinuxcn`), EndeavourOS (`endeavouros`), Manjaro (`manjaro`), and RebornOS (`rebornos`).
- **Pacman Configuration Discovery Engine (`src/mirrors/discovery.rs`)**:
  - AST-style parsing of `/etc/pacman.conf` and nested `Include` files with recursive loop prevention and wildcard resolution.
  - Accurate status detection: `Detected`, `NotConfigured`, `PartiallyConfigured`, `MissingMirrorlist`, `BackendUnavailable`, and `Unsupported`.
  - Automatic deduplication of mirrorlist targets across repository sections.
- **Multi-Backend Ranking Engine (`src/mirrors/ranking.rs`)**:
  - Reflector backend for Arch Linux with country filtering, protocol restrictions, sorting, and age limits.
  - Verified `rate-mirrors` provider integration with argument safety and output validation.
  - Native tooling adapter interface for distribution-specific ranking tools. The current source refuses backends that cannot produce a separate candidate; Manjaro selects `rate-mirrors` when `pacman-mirrors` is absent; detected native ranking is currently refused.
  - Pre-application candidate validation in Rust, protecting system files against empty output, invalid URLs, or failed rankings.
- **Real-Time Mirror Benchmarking (`src/mirrors/benchmark.rs`)**:
  - Live reachability, HTTP status, latency (ms), and download throughput (KB/s) measurements.
  - Sequential benchmarking with bounded curl request timeouts; cancellation is checked between mirrors (<kbd>Esc</kbd> leaves the view).
- **Mirrorlist Backup & Safe Restoration (`src/mirrors/backup.rs`)**:
  - Automated timestamped backups (`<filename>.bak.<timestamp>`) prior to any file modification.
  - History viewer, backup file integrity validation, and atomic restoration.
- **Interactive TUI Mirror Management Screen (`src/screens/mirrors.rs`)**:
  - Main provider overview table with live detection and backend status indicators.
  - Detailed provider inspector showing associated repos, resolved paths, and active mirror lists.
  - Bulk provider selection and queued generation commands. The current workflow retains a single pending plan; rank providers individually to complete validation and application for each.
  - User-registered custom provider management stored in `~/.config/archman/custom_mirrors.conf`.

- **Integrated Repository Actions inside Mirror Management (`src/screens/mirrors.rs` & `src/screens/registry.rs`)**:
  - Integrated direct third-party repository enablement and removal directly into `MirrorsScreen` for Chaotic-AUR, CachyOS, and BlackArch via <kbd>E</kbd> (Enable repository) and <kbd>X</kbd> (Remove repository).
  - Streamlined Tab 4 to a single, comprehensive **Mirror Management** category, completely eliminating repetitive submenus.
- **Direct Embedded Mirror Management in Dashboard (`src/screens/home.rs`)**:
  - Embedded the full mirror provider management table and contextual shortcuts pane directly into the dashboard's right-hand pane when Tab 4 (`🌍 Mirror Management`) is selected.
  - Presents mirror providers, active target counts, backend statuses, and live keybindings immediately in a clean settings-pane layout without requiring an extra Enter press on a redundant single-action menu.
- **Dedicated Shortcuts Pane in Mirror Management (`src/screens/mirrors.rs`)**:
  - Replaced the cramped 1-line footer with a full multi-column boxed shortcuts pane styled after linutil and archman command list conventions.
  - Dynamically displays mode-specific keybindings for Provider List, Detail View, Bulk Ranking, Benchmarking, Backup Restoration, and Custom Provider management.
  - Added dedicated <kbd>E</kbd> (Enable repository) and <kbd>X</kbd> (Remove repository) shortcut entries for instant third-party distribution setup and teardown directly from the shortcuts pane.
  - Responsive layout dynamically adapting between 3 columns (wide terminals), 2 columns (standard terminals), and 1 column/compact fallback (small viewports).
  - Dynamic content-hugging panel height automatically calculated from the active mode's item count and column count, eliminating empty blank rows at the bottom of the shortcuts box.
- **Human-Readable Mirror Backup Timestamps & Live-Time Backup Management (`src/mirrors/backup.rs` & `src/screens/mirrors.rs`)**:
  - Converted all mirror backup timestamps from raw epoch values (e.g. `epoch-1730355678`) into formatted `YYYY-MM-DD HH:MM:SS` date/time strings.
  - Added structured tabular column headers (`Backup File`, `Created / Modified`, `Mirrors`, `Size`) to the TUI backup history viewer.
  - Formatted confirmation restore prompts with clean human-readable date and time.
  - Deleting a backup (<kbd>d</kbd>/<kbd>x</kbd>/<kbd>Delete</kbd>) immediately deletes the archive file on disk and clears it from the backup list in live time without truncating the screen stack or popping back to the dashboard.
  - Backup creation (<kbd>b</kbd>) is available from mirror management. The current source runs creation through the embedded runner and refreshes history after completion.

### Fixed
- **Process Interruption via Ctrl+C (`src/app.rs`)**:
  - Routed <kbd>Ctrl</kbd>+<kbd>C</kbd> while an external command is actively running directly to the embedded runner pane ([`RunPane::handle_key`](src/screens/runpane.rs)).
  - Forwards `SIGINT` (`\x03`) to child processes (e.g. `pacman`, `yay`, `reflector`, `rate-mirrors`), allowing long-running operations to be safely interrupted without terminating `archman`.
  - Preserved global <kbd>Ctrl</kbd>+<kbd>C</kbd> application exit when no command is running.

## [2.2.1] - 2026-09-25

### Added
- **Streamlined Repository Submenus (`Add Repositories` & `Remove Repositories`)**:
  - Replaced repetitive top-level repository actions in Tab 4 (`🌍 Mirrors & Repos`) and `MirrorsScreen` with structured submenus.
  - Interactive status badges displaying real-time configuration status (`enabled` / `not enabled`) for each repository.
- **Repository Removal Actions**:
  - **Chaotic-AUR Removal**: strips `[chaotic-aur]` pacman configuration, purges `chaotic-keyring` & `chaotic-mirrorlist`, deletes GPG keys, and syncs databases.
  - **CachyOS Removal**: executes official uninstaller (`cachyos-repo.sh --remove`), cleans pacman configuration and mirrorlists, removes keyrings, and refreshes package databases.
  - **BlackArch Removal**: removes `[blackarch]` pacman directives, purges `blackarch-keyring` & `blackarch-mirrorlist`, and resyncs databases.
- **Homebrew Uninstallation**:
  - Added **Uninstall Homebrew (brew)** under `⭐ Extras`.
  - Executes official uninstaller script non-interactively, strips shellenv integration from `~/.bashrc` and `~/.zshrc`, removes `/usr/local/bin/brew` symlinks, and cleans Linuxbrew directories.

## [2.2.0] - 2026-09-25

### Added
- **Chaotic-AUR Repository Enable Option**:
  - Keyring import/local signing for Chaotic-AUR GPG keys (`FBA220DFC880C036` and `3056513887B78AEB`).
  - Automated installation of `chaotic-keyring` and `chaotic-mirrorlist`.
  - Appends `[chaotic-aur]` configuration to `/etc/pacman.conf` with automatic backup (`/etc/pacman.conf.bak`) and database sync (`pacman -Sy`).
- **CachyOS Optimized Repositories Enable Option**:
  - Official CachyOS repository setup integrating automated hardware instruction set detection (`x86-64-v3`, `x86-64-v4`, `znver4`).
  - Installs GPG keyring and mirrorlists, configures `/etc/pacman.conf`, and synchronizes package databases.
- **Homebrew (brew) Installation Option**:
  - One-click installer for Homebrew on Linux under `⭐ Extras` and reported in `Dependency Check`.
  - Automates installation of base build dependencies (`base-devel`, `procps-ng`, `curl`, `git`, `file`).
  - Sets up shell environment integration (`eval "$(/home/linuxbrew/.linuxbrew/bin/brew shellenv)"`) in `~/.bashrc` and `~/.zshrc`.
- **BlackArch Pentesting Repository & Tool Options**:
  - One-click enablement for the BlackArch penetration testing repository using official `strap.sh`.
  - Added new "BlackArch Security & Pentesting Essentials" curated group to Package Groups (`⭐ Extras ▸ Package Groups`).

## [2.1.0] - 2026-09-09

### Added
- **Centralized Command & Transaction Engine (`src/cmd.rs`)**:
  - Introduced `CommandSpec` to decouple command parameters, execution mode, and logging concerns from UI screens.
  - Implemented `CommandEngine` with explicit `CommandMode::Capture` and `CommandMode::Interactive`.
  - Structured execution status via `CommandStatus` (`Success`, `Exited`, `Signaled`).
- **Independent Confirmation Controls**:
  - Independent `CONFIRM_ACTIONS` (Archman UI confirmation prompt) and `NATIVE_CONFIRM` (underlying package manager `--noconfirm` injection) settings.
  - Backward-compatible default `NATIVE_CONFIRM=true`.
  - Four fully tested confirmation combinations covering interactive prompts and non-interactive workflows.
- **PTY Hardening (`src/pty.rs`)**:
  - Controlling terminal (`TIOCSCTTY`) and session setup (`setsid`).
  - Single-owner process lifecycle with dedicated reaper worker thread, preventing double-waitpid races.
  - Signal-safe termination (`signal`, `kill`) preventing PID recycling races.
  - Non-blocking dynamic terminal resizing with dimension clamping.
  - Mutex poisoning protection via `.unwrap_or_else(|p| p.into_inner())`.
- **Preflight Checks & Transaction Preview (`src/tx.rs`, `src/screens/preview.rs`)**:
  - Automated preflight inspection: database lock check (live PID vs stale lock), binary resolution in `PATH`, non-interactive privilege verification, network route inspection, root disk space thresholds (`100 MB` block, `1 GB` warning), and target name validation.
  - Dedicated `PreviewScreen` presenting preflight status (`PASS`, `WARN`, `BLOCK`) and non-destructive `pacman --print` output prior to execution.
  - Honest preview limitations noted for AUR helpers and pacman `-Rns` `--nosave`.
- **Reliability & Release Infrastructure**:
  - GitHub Actions CI pipeline (`.github/workflows/ci.yml`) testing formatting, strict clippy lints, unit/integration test suites, and release builds.
  - Single version source in `Cargo.toml` derived via `env!("CARGO_PKG_VERSION")`.
  - Truthful `PreflightEnv::system()` host representation paired with deterministic `PreflightEnv::mock()` injection for hermetic test execution.
  - Comprehensive edge-case regression test suite with 101 tests passing.

### Changed
- Refactored all screens (`install`, `remove`, `update`, `packages`, `lockfile`, `mirrors`, `settingsscr`) to route external commands through the centralized engine.
- Replaced panic paths in libc calls and configuration parsing with resilient, zero-panic fallbacks.

### Known Limitations
- **Reflector Interactive Cancellation (Ctrl-C)**: While pacman transactions, AUR helpers, and shell commands respond immediately to `Ctrl-C` (terminal interrupt), `reflector` currently does not cleanly terminate upon `Ctrl-C` in the embedded runner and should be allowed to run to completion or interrupted externally. This is scheduled for refinement in a future patch.

---

## [2.0.0] - 2026-08-26

### Added
- Complete rewrite in Rust using `ratatui` and `crossterm`.
- Embedded pseudo-terminal command runner.
- Fuzzy search across package actions and repositories.
- Live system dashboard with dependency checking and mirror management.
