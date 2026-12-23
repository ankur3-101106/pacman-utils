# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

archman — an interactive TUI system manager for Arch Linux (pacman + AUR). A native **Rust** application built on **ratatui** + **crossterm**, styled after LinUtil: a two-pane browser (category sidebar → flat action list), description pane, ASCII logo header, per-category accent colors, and a `?` cheatsheet overlay. Use the styling helpers in `widgets.rs`, which honor `NO_COLOR` for colors while preserving emphasis. Some existing screens still hard-code colors; do not copy that pattern. The original bash implementation was removed in v2; its sources remain reachable in git history.

Dashboard categories and action entries are declared in `screens/registry.rs`: categories (`CatDef`) hold flat lists of actions (`ActionDef`), and each action either opens a screen (`Launch::Screen(fn(&App) -> Box<dyn Screen>)`) or runs immediately behind an optional confirmation (`Launch::Run(RunSpec)` with tag/confirm/danger/build/ok_msg/fail_msg/done_log). New dashboard actions need a registry entry and a screen module; embedded mirror interactions are also routed by `home.rs` and `screens/mirrors.rs`.

## Commands

```bash
cargo build --release        # release binary at target/release/archman
cargo check                  # fast type-check (use before building)
cargo test --all             # all unit tests and render/process regressions
cargo fmt --all -- --check   # CI formatting check
cargo clippy --all-targets --all-features -- -D warnings
cargo test pushed_screen_clears_dashboard_pane # example single test
./target/release/archman     # run the TUI
./install.sh                 # build, then ask whether to install to /usr/local/bin
```

Tests live in `#[cfg(test)]` modules next to the code, including: `fuzzy.rs` (matcher), `settings.rs` (epoch/toggle round-trip), `pty.rs` (spawn/read/kill), and render regression tests using ratatui's `TestBackend` in `app.rs` and `screens/runpane.rs` (overlay bleed-through, toast placement). CI runs rustfmt, strict Clippy, Rust tests, installer syntax/Python tests, and a release build through `.github/workflows/ci.yml`.

- CLI surface: no arguments launches the TUI; `--version/-v` and `--help/-h` print and exit. An unrecognized first argument exits with status 1. The current parser only examines the first argument.
- The app mutates the system through `sudo pacman` etc. and requires a real terminal — never run it expecting non-interactive completion.
- Headless render testing works via ratatui's `TestBackend` (see the existing tests in `app.rs`/`runpane.rs` — build an `App`, `term.draw()`, assert on buffer text). For smoke-testing the *real* terminal path (raw mode, keys), drive the binary under a pty with an explicit winsize (e.g. Python `pty.fork()` + `TIOCSWINSZ`); a bare `script -qec` in CI-like shells reports a 0×0 window and renders nothing.

## Architecture

Single binary, one module per feature:

- `main.rs` — CLI flags, raw-mode/alternate-screen setup, panic hook that restores the terminal, `restore_terminal()` on normal exit and panic. Interactive commands have their own embedded PTY; there is no `enter_tui()` helper.
- `app.rs` — the core. Owns:
  - the **screen stack** (`Vec<Box<dyn Screen>>`, main menu always at index 0),
  - **modals** (`Confirm`/`Input`; Esc cancels input, Enter submits it, including an empty value),
  - toasts, and the queue of **external commands** (`ExtCmd`).
- `widgets.rs` — reusable pieces: header logo, help overlay, `Menu`, `FuzzyList`, `TextViewer`, `kv_table`, spinner. Use these helpers for styling; screens receive crossterm key events through the `Screen` trait.
- `filepicker.rs` — centered read-only popup rendered by ratatui. `App::queue_file_picker` keeps the main event loop active; directory traversal and `fzf --filter` matching run as background jobs. `Screen::on_file_selected` receives selection/cancellation. Empty lists and errors stay visible; stale query results cannot be selected. It stays available during dry-run and never hands off the real terminal or executes selected files.
- `local.rs` / `screens/localinstall.rs` — Install from File supports AppImages and native Arch packages only. Inspect without executing the source; AppImages use an unprivileged, staged copy and optional desktop entry. Native package previews must succeed before installation. Local-file targets permit spaces and shell characters because they are passed as single arguments; package-name target rules remain stricter.
- `mirrors/*` — provider-aware multi-distribution mirror manager (`model`, `registry`, `discovery`, `ranking`, `backup`, `benchmark`, `custom`).
- `sys.rs` — common system queries: pacman/AUR queries (`si`, `qi`, `-Slq`, orphans, explicit/foreign lists…), capability detection (`Caps::detect`, `has_bin`), mirror/cache/log parsing, and `Job<T>` (background thread + channel so slow/network queries don't freeze drawing).
- `screens/*` — one module per feature, each exposing small single-purpose screens implementing the `Screen` trait (`handle_key`/`poll`/`draw`/`busy`/`on_confirm`/`on_input`/`on_ext_done`). Shared helpers live in `screens/mod.rs` (`info_lines`, `args`). Query-style screens (OwnerQueryScreen, InfoQueryScreen, ImportScreen) open their input modal from `poll()` on the first tick via an `asked` flag — constructors only get `&App`.

### Conventions that span files

- **Flat state, not data enums.** Screens keep a `mode: Mode` discriminant (Copy enum) plus sibling fields (`pick: FuzzyList`, `detail: Detail`, …). Never write the matched field inside its own match arm (`self.state = …` while matching on `&mut self.state`) — it won't borrow-check; assign sibling fields instead.
- **The dispatch pitfall.** `App::dispatch` pops the top screen, runs the closure, then re-inserts it *at its original depth* so screens pushed during handling end up above it, and skipped entirely if the screen called `app.pop()`. If you change this dance, the symptom of getting it wrong is "navigation pushes a screen but the UI keeps drawing the old one".
- **External commands run in an embedded pane.** Screens call `app.queue_ext(ExtCmd::new(tag, program, &args))`; the main loop spawns the child on a pseudo-terminal (`pty.rs`) and stores an embedded `RunPane` that streams its output through a mini terminal emulator (ANSI-stripping, \r-overwrite aware). Keystrokes are forwarded to the child, so sudo passwords and pacman `[Y/n]` prompts work in-pane; `pgup/pgdn` scroll locally; closing the pane routes `(tag, exit_status)` back via `Screen::on_ext_done` (`App::complete_ext`). One pane runs at a time (`ext_active` gates the queue); `RunPane::drop` kills an abandoned child. The dashboard is a permanent shell: `App::draw` always paints `screens[0]` first, then renders whichever screen is top — and the embedded runner — into `screens[0].content_area()` (the action pane), linutil-style. When a command spawns, `App` retains the originating screen and renders the runner in the dashboard pane, preserving multi-step workflow state. Commands can attach feedback via `ExtCmd::result(ok_msg, fail_msg, done_log)`. `App` displays/logs this feedback and always delivers `Screen::on_ext_done`, including spawn failures. Border: cyan running, green success, red failure.
- **Slow queries are jobs.** Anything that can take seconds (transaction preflight/preview, AUR `-Si`/`-Ss`, package-list fetches, `checkupdates`) is spawned with `Job::spawn(label, closure)` in a screen's constructor/action; `poll()` drains the result each tick, and `busy()` surfaces the spinner overlay while pending.
- **Config compatibility.** `settings.rs` reads/writes the exact v1 format (`~/.config/archman/settings.conf`, `favorites.txt`, `archman.log`). Settings values live in a string-keyed map accessed via `app.settings()/settings_mut()`; screens that need them at draw time keep a `Snapshot` copy refreshed after changes (draw has no App access).
- **AUR helper resolution** always goes through `app.aur_helper()` / `sys::get_aur_helper` (configured helper if installed → yay → paru → None). Bulk installs split official vs AUR with one batched `pacman -Si` call (`sys::filter_official`), then queue `sudo pacman -S --needed …` followed by `<helper> -S --needed …`.
- **Logging**: user-visible actions call `app.log("VERB: message")` with the same wording style as v1 (`INSTALL:`, `REMOVE:`, `CACHE:`…).

### Transactions and Mirror Limitations

- Route package mutations through `TransactionSpec` and `PreviewScreen::from_app`; constructors prepare checks and previews in a background `Job`. Reject execution while preparation is pending or preflight is blocked. Preserve independent `CONFIRM_ACTIONS` and `NATIVE_CONFIRM` controls.
- `App::queue_ext` and launch both enforce `DRY_RUN`; direct filesystem operations need their own appropriate guard. This mode permits user configuration, favorites, exports, and logs to change.
- Ranking uses private candidate workspaces, Rust output validation, and destination-side atomic staging with destination ownership/mode and a required backup. Retain the plan until application finishes so its workspace stays alive. Native tools that cannot emit a separate candidate are refused.
- Benchmarks are sequential. Cancellation is checked between mirrors, and fallback DNS lookup is not separately bounded. `RateMirrorsOptions.timeout_ms` is currently unused.
- Bulk selection queues generation commands but currently retains only one pending ranking plan; do not describe it as independently completing every selected provider. The README recommends ranking one provider at a time.

### Adding an action

1. Add `src/screens/<feature>.rs` with a `Screen` impl following the flat-state convention (or a `RunSpec` builder for one-shot commands).
2. Register the module in `src/screens/mod.rs`.
3. Add an `ActionDef` row to the right category in `screens/registry.rs`.

Registry macro gotcha: in `action!`, the `run = …` arm must stay **before** the plain arm — `run = run_spec!(…)` otherwise parses as an assignment expression and silently matches the wrong arm.

### Global keys (App::on_key)

While the cheatsheet overlay is open, any key closes it. A running embedded pane receives keystrokes, including Ctrl+C as a terminal interrupt; a finished pane closes on any key. Outside these cases Ctrl+C quits, then modals and the top screen handle other keys. Home-specific: digits 1–7 jump categories, tab/shift+tab switch, `/` searches all actions, `?` toggles help, `q` quits.
