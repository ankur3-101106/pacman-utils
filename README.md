<div align="center">

  <img src="img/archman-logo.svg" alt="archman logo" width="200" />

  # archman

  **Interactive Arch Linux System Manager & TUI Dashboard**

  *A fast, keyboard-driven terminal dashboard engineered in native Rust for seamless package management, mirror ranking, and system maintenance.*

  <br />

  <a href="https://www.archlinux.org/"><img src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&logo=arch-linux&logoColor=white" alt="Arch Linux" /></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" /></a>
  <a href="https://github.com/ratatui/ratatui"><img src="https://img.shields.io/badge/Ratatui_TUI-3B007D?style=for-the-badge&logo=windowsterminal&logoColor=white" alt="Ratatui" /></a>
  <a href="https://github.com/ankur3-101106/pacman-utils/releases"><img src="https://img.shields.io/badge/Version-2.4.0-1E89C8?style=for-the-badge" alt="version" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL_2.0-5856D6?style=for-the-badge" alt="GPL-2.0" /></a>

  <br />

  [**Installation**](#-installation) •
  [**Overview**](#-overview) •
  [**Features**](#-features) •
  [**Preflight & Preview**](#-preflight-checks--transaction-preview) •
  [**Keybindings**](#-keyboard-shortcuts) •
  [**Embedded Runner**](#-embedded-command-runner) •
  [**Configuration**](#-configuration)

</div>

---

## 📦 Installation

Current release: **[archman v2.4.0](https://github.com/ankur3-101106/pacman-utils/releases/tag/v2.4.0)**. This version adds local AppImage/Arch-package installation and an in-TUI file picker. See the [v2.4.0 changelog](CHANGELOG.md#240---2026-12-23) for the complete changes. The TUI version label and `archman --version` both use the package version.

### Requirements

Run on Arch Linux or a compatible Linux distribution with `pacman` and a real interactive terminal. Build from source on the destination machine when a matching release binary is unavailable. The provider registry recognizes several distributions and repository providers; recognition alone does not establish full system compatibility.

For source installation, install the build tools first:

```bash
sudo pacman -S --needed base-devel rust git curl
```

Run the installer as your normal user. It requests `sudo` only for installation to `/usr/local/bin/archman`.

### Quick Install

Install `archman` system-wide with a single command:

```bash
curl -fsSL https://raw.githubusercontent.com/ankur3-101106/pacman-utils/main/install.sh | bash
```

> [!TIP]
> This command downloads and executes `install.sh`, builds an optimized binary using the lockfile, and asks whether to install it to `/usr/local/bin/archman`. If a temporary clone was used and installation is declined or no terminal is available, it saves `./archman` in the current directory.

To explicitly accept installation without the installer prompt:

```bash
curl -fsSL https://raw.githubusercontent.com/ankur3-101106/pacman-utils/main/install.sh | bash -s -- --yes
```

`sudo` may still request your password. Review the script in a local clone if you prefer to inspect it before execution.

### Build from Source (Local Clone)

```bash
git clone https://github.com/ankur3-101106/pacman-utils.git
cd pacman-utils
./install.sh
```

### Direct Release Binary

The **v2.4.0** [archman binary](https://github.com/ankur3-101106/pacman-utils/releases/download/v2.4.0/archman) targets Linux x86_64 and requires glibc 2.39 or newer. Download [SHA256SUMS](https://github.com/ankur3-101106/pacman-utils/releases/download/v2.4.0/SHA256SUMS) alongside it and verify with `sha256sum -c SHA256SUMS`.

Check the [Releases](https://github.com/ankur3-101106/pacman-utils/releases) page for downloadable assets. If a release supplies an `archman` binary, verify that its architecture and Linux runtime requirements match your machine before installing the downloaded file:

```bash
file ./archman
sudo sh -c '
  set -eu
  stage=$(mktemp /usr/local/bin/archman.XXXXXX)
  trap '\''rm -f -- "$stage"'\'' EXIT
  trap '\''exit 1'\'' HUP INT TERM
  install -m 755 -- "$1" "$stage"
  mv -fT -- "$stage" /usr/local/bin/archman
' archman-install ./archman
archman --version
```

The repository CI builds and checks a binary on Ubuntu; it does not publish release assets or promise a portable static binary. Source builds use your local toolchain and runtime.

### Update or Uninstall

To update a source installation, update your clone and run `./install.sh` again. The installer stages the new binary beside the destination and replaces it atomically. `CARGO_TARGET_DIR` is honored for build output; the install destination remains `/usr/local/bin/archman`.

To remove an installation made by this installer:

```bash
sudo rm -- /usr/local/bin/archman
```

User settings, favorites, and logs remain in `~/.config/archman/`; remove that directory separately if you also want to discard them.

---

## 🚀 Overview

**archman** is a native **Rust** TUI (built on [ratatui](https://github.com/ratatui/ratatui) + [crossterm](https://github.com/crossterm-rs/crossterm)) inspired by [LinUtil](https://github.com/ChrisTitusTech/linutil). Everything lives in one cohesive dashboard:

- 🗂️ **Category Sidebar:** Category switching with a startup summary of CPU model, total RAM, root disk capacity, and GPU
- 📋 **Flat Action List:** Curated maintenance and package operations with real-time descriptions
- 🔍 **Global Fuzzy Search:** Filter and launch any action across categories in milliseconds
- 💻 **Embedded Command Runner:** Pacman, AUR helpers (`yay`/`paru`), and `reflector` execute directly inside the pane, forwarding keystrokes (`sudo` passwords, `[Y/n]` prompts) in real-time

<details>
<summary><b>View Retro ASCII Banner</b></summary>

```text
 █████╗ ██████╗  ██████╗██╗  ██╗███╗   ███╗ █████╗ ███╗   ██╗
██╔══██╗██╔══██╗██╔════╝██║  ██║████╗ ████║██╔══██║████╗  ██║
███████║██████╔╝██║     ███████║██╔████╔██║███████║██╔██╗ ██║
██╔══██║██╔══██╗██║     ██╔══██║██║╚██╔╝██║██╔══██║██║╚██╗██║
██║  ██║██║  ██║╚██████╗██║  ██║██║ ╚═╝ ██║██║  ██║██║ ╚████║
╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝╚═╝  ╚═╝╚═╝     ╚═╝╚═╝  ╚═╝╚═╝  ╚═══╝
```

</details>

<br />

<p align="center">
  <img src="img/archman-v2.4.0-dashboard.png" alt="archman v2.4.0 dashboard with Install from File, category sidebar and system summary" width="100%" />
</p>

*archman v2.4.0 — dashboard. The version appears below the ARCHMAN logo.*

---

## ✨ Features

| | Feature | Description |
|---|---|---|
| 📦 | **Packages** | Install (official + AUR or local AppImage/Arch package files, dry-run mode), search, remove (3 strategies), browse, file ownership, package info, history, transaction log, reinstall, orphans, export/import lists |
| 🛡 | **Preflight & Preview** | Preflight safety checks (database lock, active PIDs, disk space, privileges, network) and non-destructive transaction previews before execution |
| ⬆ | **System** | Update check (`checkupdates`), database refresh, full upgrades via pacman or your AUR helper |
| 🧹 | **Maintenance** | Cache cleaning (`paccache -rkN`, `-Sc`, `-Scc`), `db.lck` inspection and manual removal |
| 🌍 | **Mirrors & Repos** | Mirror discovery for 12 built-in providers, Reflector & `rate-mirrors` ranking, real-time benchmarking, backup/restore, bulk selection, custom providers |
| 📊 | **Information** | System dashboard, dependency check with one-key installs |
| ⭐ | **Extras** | Favorite packages, 13 curated package groups (incl. BlackArch pentesting tools), list import, Homebrew (`brew`) installer & uninstaller |
| ⚙ | **Settings** | AUR helper (`yay`/`paru`), dry-run mode, independent confirmation controls, logging, cache retention |

---

## Install from File

Open **Packages → Install from File** or press **f** in that screen to open a centered file-picker window inside the dashboard, like the **?** shortcuts overlay. Type part of a filename, use **↑/↓** to select it, and press **Enter**. The popup uses [`fzf`](https://github.com/junegunn/fzf) for matching in the background. Press **Enter** again in the file details to open the transaction preview. **Esc** or **Ctrl+C** closes only the picker; **Ctrl+U** clears the search.

The picker lists supported files under your home and current directories, skipping hidden directories, `node_modules`, and `target`. Press **f** to browse again or **m** to enter a path manually (including paths outside those directories). If `fzf` is unavailable, manual entry opens automatically. Scanning runs in the background, and an empty list stays open with an explanation rather than disappearing. Symlinked download directories are included, with cycle detection. Manual paths support `~/`, relative paths, and spaces; enter them without shell quotes or backslash escaping. File selection also works in dry-run mode.

| File | Installation |
|---|---|
| `.AppImage` (type 1 or 2) | Checks the file header, copies to `~/.local/share/archman/appimages/<filename>`, and sets executable permissions. Press **d** before previewing to toggle creation of a desktop-menu launcher. |
| Native Arch packages, such as `.pkg.tar.zst` and `.pkg.tar.xz` | Uses [`pacman -U`](https://man.archlinux.org/man/pacman.8), with a print-only preview. A failed package preview blocks installation. Pacman retains its package checks and may download missing dependencies. |

Generic `.tar.gz`, `.tar.xz`, `.zip`, other portable archives, and source builds are unsupported. Native package suffixes also include `.pkg.tar`, `.pkg.tar.gz`, `.pkg.tar.bz2`, `.pkg.tar.lz4`, and `.pkg.tar.lzo`; pacman must validate their contents.

AppImages are copied without being executed, extracted, or built. Installation uses your user account, and an existing AppImage with the same filename is replaced atomically; the preview identifies replacements. Optional launchers are written to `~/.local/share/applications/archman-<filename>.desktop`, using the [desktop-entry quoting rules](https://specifications.freedesktop.org/desktop-entry-spec/latest/exec-variables.html). AppImages are separate from pacman's installed-package list. To remove one, delete its installed file and its matching launcher, if created.

Both flows use transaction previews and `CONFIRM_ACTIONS`. `DRY_RUN=true` prevents installation and launcher creation. Native packages also respect `NATIVE_CONFIRM`.

![archman v2.4.0 centered file-picker overlay](img/archman-v2.4.0-file-picker.png)

*The v2.4.0 picker stays inside the dashboard. Example filenames are demonstration data; no application installation is running.*

## 🛡 Preflight Checks & Transaction Preview

Install/remove/reinstall/orphan-removal transactions, full upgrades, database refreshes, and cache cleaning use an interactive **Transaction Preview**. Checks and package-manager preview commands run in a background job; execution stays disabled until preparation finishes. Package groups, favorites, imports, dependency installers, and repository setup can queue commands directly and do not all provide this transaction screen.

- **Preflight Checks:**
  - **Database Lock:** Verifies `/var/lib/pacman/db.lck` is not present, checking for active pacman processes. Blocks if locked.
  - **Executables:** Checks the selected command and, for `sudo`, its first executable argument in `PATH`. Blocks if missing.
  - **Root / Sudo:** Checks for root privileges or cached `sudo` credentials. Warns if password prompt will be required.
  - **Network:** Detects network interface state for operations requiring remote mirrors.
  - **Disk Space:** Evaluates root partition free space (blocks if < 100 MiB, warns if < 1 GiB).
  - **Target Safety:** Rejects invalid shell characters or empty target specifications.
- **Transaction Preview:** Runs non-destructive `pacman --print` to inspect resolved targets and download URLs. Preview limitations are noted when using AUR helpers or operations where non-destructive simulation is unsupported.

The Lock File screen shows detected pacman processes but still permits manual lock removal. Only remove `db.lck` after verifying that no package transaction is active.

---

## ⚙ Confirmation Architecture

Confirmation controls are strictly separated for safety and flexibility:

| Setting | Purpose | Default |
|---|---|---|
| `CONFIRM_ACTIONS` | Controls whether **archman's TUI** prompts for confirmation before launching operations | `true` |
| `NATIVE_CONFIRM` | Controls whether the **underlying package manager** (`pacman`/`yay`/`paru`) prompts natively (when `false`, appends `--noconfirm` to supported transactions) | `true` |
| `DRY_RUN` | Shows transaction previews and blocks queued interactive commands | `false` |

---

## 🌍 Provider-Aware Mirror Management

`archman` includes a provider-aware mirror manager that replaces the traditional single-mirrorlist assumption with independent discovery and management across repository providers.

### Supported Built-in Providers

| Provider | Identifier | Ranking Backend | Distribution / Type |
|---|---|---|---|
| Arch Linux | `arch` | Reflector / rate-mirrors | Official Arch Linux |
| CachyOS | `cachyos` | rate-mirrors | Optimized x86-64-v3/v4/zen4 packages |
| Arch4edu | `arch4edu` | rate-mirrors | Academic & research software |
| Arch Linux ARM | `archarm` | rate-mirrors | ARMv7/AArch64 packages |
| ArcoLinux | `arcolinux` | rate-mirrors | ArcoLinux desktop ecosystem |
| Artix Linux | `artix` | rate-mirrors | OpenRC/runit/s6 distribution |
| BlackArch | `blackarch` | rate-mirrors | Penetration testing & security |
| Chaotic-AUR | `chaotic-aur` | rate-mirrors | Pre-built automated AUR binaries |
| Arch Linux CN | `archlinuxcn` | rate-mirrors | Community Chinese localized packages |
| EndeavourOS | `endeavouros` | rate-mirrors | EndeavourOS desktop packages |
| Manjaro | `manjaro` | rate-mirrors / native detection (see limitation below) | Manjaro branch repositories |
| RebornOS | `rebornos` | rate-mirrors | RebornOS desktop distribution |

### Key Capabilities

- **Automatic Provider Discovery:**
  - Safely parses `/etc/pacman.conf` and nested `Include` files (including directory wildcard patterns such as `/etc/pacman.conf.d/*.conf`).
  - Resolves actual filesystem paths and associates repository sections with known distributions without modifying `pacman.conf`.
  - Distinguishes exact statuses: `Detected`, `Not Configured`, `Partially Configured`, `Missing Mirrorlist`, `Backend Unavailable`, and `Unsupported`.
- **Multi-Backend Ranking Engine:**
  - **Reflector Adapter:** Country filtering, protocols (HTTPS), latest mirrors, sorting criteria, and maximum mirror age.
  - **rate-mirrors Integration:** Provider subcommands, output limits, protocol selection, and country filtering. Ranking duration depends on the external tool; archman does not currently apply its `timeout_ms` option.
  - **Native Tooling:** Native backends that cannot write a separate preview candidate are refused before execution. Manjaro selects native `pacman-mirrors` when it is installed, so ranking is currently refused in that case; otherwise its configured backend is `rate-mirrors`.
- **Ranking Safety Pipeline:**
  1. Resolves and validates exact target mirrorlist paths.
  2. Creates a private temporary workspace and exclusively creates the candidate file.
  3. Generates candidate mirror output inside that workspace.
  4. Checks for non-empty output and active `Server` entries with supported URL prefixes before modifying the destination. These checks do not establish mirror availability or package authenticity.
  5. Shows the validated mirror count and destination, and requests confirmation when `CONFIRM_ACTIONS=true`. A full candidate diff is not shown in this step.
  6. Stages the candidate beside the destination, preserves destination permissions and ownership, creates a timestamped safety backup, and atomically replaces the target.
  7. Cleans up staging files on failure and releases the candidate workspace on completion or cancellation.
- **Real-Time Mirror Benchmarking:**
  - With `curl`, collects HTTP status, connection latency (ms), and download throughput (KB/s). Without `curl`, the fallback only tests TCP connectivity; its displayed success status does not represent an HTTP response.
  - Tests one mirror at a time. The `curl` path uses a 3-second connection timeout and a 5-second total timeout; fallback DNS resolution is not separately bounded.
  - <kbd>Esc</kbd> leaves the benchmark view and requests cancellation. The worker checks cancellation between mirrors; an active request may continue until it finishes or times out.
  - Can benchmark the selected provider or all detected providers.
- **Backup & Restore Management:**
  - Separate timestamped backups per mirrorlist file.
  - Interactive backup history browser with file size and active mirror counts.
  - The Rust backup-validation helper checks for active server entries with supported URL prefixes; the interactive restore path does not currently call that helper automatically. Inspect a backup before restoring it. Restoration stages a copy beside the destination, creates a safety backup, and atomically replaces the target while preserving destination ownership and permissions.
- **Bulk Ranking Workflow:**
  - Interactive multi-provider selection (<kbd>Space</kbd> / <kbd>a</kbd>).
  - Lists selectable providers and their backends.
  - **Current limitation:** multiple generation commands can be queued, but the screen retains one pending plan. Rank one provider at a time for a complete validation and application workflow.
- **Custom Provider Registration:**
  - Register custom repositories and mirrorlists stored in `~/.config/archman/custom_mirrors.conf`.
  - Validates paths, unique identifiers, and backend configurations.


---

## ⌨ Keyboard Shortcuts

These are dashboard bindings; feature screens and active runners handle keys according to their displayed hints. In particular, `q` usually returns from a feature screen and quits at the dashboard.

| Key | Action |
|:---|:---|
| <kbd>↑</kbd> / <kbd>↓</kbd> (<kbd>k</kbd> / <kbd>j</kbd>) | Move selection |
| <kbd>/</kbd> | Search all actions |
| <kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd> | Next / previous category |
| <kbd>1</kbd> … <kbd>7</kbd> | Jump straight to category number |
| <kbd>g</kbd> / <kbd>G</kbd> | First / last action |
| <kbd>Enter</kbd> | Run or open the selected action |
| <kbd>Esc</kbd> | Go back · clear search filter |
| <kbd>q</kbd> | Quit from the dashboard; return from most feature screens |
| <kbd>?</kbd> | Shortcut cheatsheet overlay |
| <kbd>Ctrl</kbd>+<kbd>c</kbd> | Quit / interrupt running command |

> [!NOTE]
> **Accessibility First**
> Categories have numbers, selection has a cursor glyph and emphasis, and statuses pair icons (`✔ ⚠ ✘`) with text. Setting `NO_COLOR=1` disables colors supplied by the shared theme helpers while preserving emphasis. Some screens still specify colors directly, so complete monochrome rendering is not yet guaranteed.

---

## 🖥 Embedded Command Runner

Queued interactive commands run on a dedicated pseudo-terminal (PTY) **inside the action pane**:

- **Live Output Streaming:** Progress bars, downloads, and package builds render cleanly in real time
- **Interactive Forwarding:** `sudo` password prompts and pacman `[Y/n]` confirmations work directly in-pane
- **Color-Coded Status Borders:** Border highlights in **cyan** while running, **green** on success, and **red** on failure
- **Clean Signal Handling:** <kbd>Ctrl</kbd>+<kbd>c</kbd> sends terminal interrupt; forced cancellation reaps child processes without PID recycling risks
- **Scrollback History:** Navigate output logs smoothly with <kbd>PgUp</kbd> and <kbd>PgDn</kbd>
- **Screen State:** The embedded runner preserves the originating screen so completion callbacks can continue multi-step workflows. Close a finished runner with any key to deliver its result.

> [!IMPORTANT]
> **Note on Interactive Cancellation**
> <kbd>Ctrl</kbd>+<kbd>c</kbd> sends a terminal interrupt to a running command; its response depends on the program. `reflector` may not exit cleanly on this interrupt in the embedded runner. When no runner or modal/overlay is handling input, the shortcut quits archman.

---

## 🔧 Dependencies

| Dependency | Status | Purpose |
|:---|:---:|:---|
| `pacman` | **Required** | Core Arch Linux package manager |
| `sudo` | **Required for privileged actions** | Runs package and system maintenance commands |
| `curl` | *Optional at runtime* | HTTP mirror benchmarking and downloaded repository installers |
| `pciutils` | *Optional* | GPU identification through `lspci` |
| `fzf` | *Optional* | Fuzzy matching in the Install from File popup; manual entry remains available |
| Rust Toolchain | **Build Only** | [rustup](https://rustup.rs) or `sudo pacman -S rust` |
| `yay` / `paru` | *Optional* | AUR helper integration |
| `brew` | *Optional* | Homebrew package manager support |
| `reflector` | *Optional* | Arch Linux mirrorlist ranking & filtering |
| `rate-mirrors` | *Optional* | Fast multi-distribution mirror ranking |
| `pacman-contrib` | *Optional* | Cache cleaning (`paccache`) & update checks (`checkupdates`) |

---

## ⚙ Configuration

Configuration uses `$HOME/.config/archman/`. The settings file is created on first launch; other files are created when their features are used. `XDG_CONFIG_HOME` is not currently consulted:

| File | Purpose |
|:---|:---|
| `settings.conf` | AUR helper, dry-run mode, confirmation toggles, logging, cache retention |
| `favorites.txt` | Your starred / favorite packages list |
| `custom_mirrors.conf` | User-defined custom mirror providers and repositories |
| `archman.log` | Historical activity and execution log |

### Settings and Defaults

`settings.conf` uses unquoted `KEY=value` lines. Blank lines and lines starting with `#` are ignored. Edit it while archman is closed, or use Settings in the TUI.

```ini
AUR_HELPER=yay
DRY_RUN=false
CONFIRM_ACTIONS=true
NATIVE_CONFIRM=true
LOG_ENABLED=true
PACCACHE_KEEP=3
```

`AUR_HELPER` selects `yay` or `paru`; if the configured helper is unavailable, resolution tries `yay`, then `paru`. Boolean settings recognize the exact value `true`. `PACCACHE_KEEP` is the number of recent versions retained by `paccache`.

`DRY_RUN=true` blocks queued interactive commands and shows supported transaction previews. Read-only queries may still run, and settings, favorites, custom-provider edits, exports, and logging can still write user files; dry-run mode is not a filesystem sandbox. Keep `CONFIRM_ACTIONS=true` for TUI confirmations and `NATIVE_CONFIRM=true` for package-manager prompts.

### Favorites and Custom Providers

`favorites.txt` contains one package name per line. For example:

```text
firefox
ripgrep
```

A custom provider record in `custom_mirrors.conf` looks like:

```ini
[my-arch-mirrors]
name = My Arch mirrors
mirrorlist = /etc/pacman.d/my-arch-mirrors
backend = rate-mirrors
backend_args = arch
repos = core,extra
```

The identifier accepts letters, digits, hyphens, and underscores. Use an absolute mirrorlist path. `backend_args` is the provider subcommand for `rate-mirrors` or the country filter for `reflector`; it is not an arbitrary shell command. Custom registration describes an existing mirrorlist and does not enable repositories in `pacman.conf`. Native backends that cannot produce a separate candidate are refused.

---

## 📖 Usage

```bash
# Launch the interactive dashboard
archman

# Check current version
archman --version

# Display CLI help and options
archman --help
```

---

## 🏗 Project Structure

```
pacman-utils/
├── Cargo.toml            # package manifest — archman v2.4.0
├── Cargo.lock            # locked dependency versions
├── install.sh            # builds (release), then asks to install to /usr/local/bin
├── img/
│   ├── archman-logo.svg  # official logo
│   ├── archman-v2.4.0-dashboard.png   # current dashboard
│   ├── archman-v2.4.0-file-picker.png # centered file picker
│   └── snapshot.png      # historical v2.2.1 dashboard screenshot
├── LICENSE               # GPL-2.0
├── .github/
│   └── workflows/
│       └── ci.yml        # CI workflow (formatting, linting, tests, release build)
└── src/
    ├── main.rs           # entry point: CLI flags, terminal lifecycle, panic hook
    ├── app.rs            # App core: screen stack, modals, toasts, event loop, command queue
    ├── cmd.rs            # centralized command engine (CommandSpec, CommandEngine, execution modes)
    ├── tx.rs             # transaction layer: specifications, preflight checks, preview generation
    ├── pty.rs            # hardened pseudo-terminal execution for embedded commands
    ├── widgets.rs        # logo, menus, fuzzy lists, text viewers, theme helpers, cheatsheet
    ├── settings.rs       # ~/.config/archman — settings, favorites, activity log
    ├── sys.rs            # pacman / AUR / reflector wrappers, capability detection, background jobs
    ├── fuzzy.rs          # subsequence fuzzy matcher
    ├── filepicker.rs     # centered file picker with background discovery and fzf matching
    ├── local.rs          # local AppImage and native package installation plans
    ├── mirrors/
    │   ├── mod.rs           # mirror module exports
    │   ├── model.rs         # providers, targets, capabilities, results
    │   ├── registry.rs      # built-in provider definitions
    │   ├── discovery.rs     # pacman configuration and mirrorlist parsing
    │   ├── ranking.rs       # candidate generation and atomic replacement
    │   ├── backup.rs        # backup history, validation, restore, deletion
    │   ├── benchmark.rs     # sequential HTTP/TCP benchmarks
    │   └── custom.rs        # custom-provider configuration
    └── screens/
        ├── mod.rs           # module registry + shared helpers
        ├── registry.rs      # declarative category → action table (the whole UI surface)
        ├── home.rs          # two-pane dashboard (sidebar + action pane)
        ├── runpane.rs       # embedded command runner pane
        ├── preview.rs       # transaction preflight & preview modal screen
        ├── install.rs       # install packages — fuzzy search, details, review, install
        ├── localinstall.rs  # Install from File: path selection, inspection, launcher toggle
        ├── search.rs        # search official repos + AUR
        ├── remove.rs        # remove packages (-R / -Rs / -Rns)
        ├── packages.rs      # browse, files, owner query, info, history, txn log, reinstall, orphans
        ├── update.rs        # update check, database refresh, full upgrades
        ├── lockfile.rs      # inspect / manually remove pacman's db.lck
        ├── mirrors.rs       # provider management, ranking, benchmarking, backup / restore
        ├── repos.rs         # third-party repository management menus
        ├── info.rs          # system dashboard
        ├── settingsscr.rs   # settings editor + dependency check
        ├── favorites.rs     # favorite packages
        ├── groups.rs        # curated package groups
        ├── exportimport.rs  # import package lists
        └── viewer.rs        # generic scrollable text viewer
```

---

## 🤝 Contributing

Contributions are welcome! To contribute:

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'feat: add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

Run the checks enforced by CI before submitting:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo build --release --locked
bash -n install.sh
python3 -m unittest discover -s scripts/tests -v
```

Tests cover settings, matching, transactions, command execution, PTYs, mirror handling, and rendering. Full guidelines are in [CONTRIBUTING.md](CONTRIBUTING.md).

---

## 🛡 Security

`archman` executes system-level operations — please report security vulnerabilities privately according to [SECURITY.md](SECURITY.md) instead of creating public issues.

---

## 📜 Code of Conduct

This project adheres to the [Contributor Covenant](CODE_OF_CONDUCT.md). By participating, you are expected to honor this code.

---

## 📄 License

Distributed under the **GNU General Public License v2.0**. See [LICENSE](LICENSE) for details.

