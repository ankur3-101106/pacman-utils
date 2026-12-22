# Contributing to archman

Thanks for your interest in improving archman! 🎉 Whether it's a bug report, a new action in the dashboard, or a rendering fix — all contributions are welcome.

## Getting started

You need a Rust toolchain ([rustup](https://rustup.rs) or `sudo pacman -S rust`) and, ideally, an Arch machine to test on — archman shells out to `pacman` and friends.

```bash
git clone https://github.com/ankur3-101106/pacman-utils.git
cd pacman-utils
cargo build --release --locked # release binary at target/release/archman
cargo check                  # fast type-check while iterating
cargo test --all             # unit, render, and process regression tests
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
./target/release/archman     # try it (requires a real terminal)
```

## How the codebase is organized

Dashboard categories and actions are declared in **`src/screens/registry.rs`**: categories hold flat lists of actions, and each action either opens a screen or runs a command directly (optionally behind a confirmation). Feature screens live in `src/screens/`; provider discovery, ranking, backups, and benchmarking live in `src/mirrors/`. The dashboard also embeds mirror interactions through `src/screens/home.rs`.

**Adding a feature is deliberately small:**

1. Create `src/screens/<feature>.rs` implementing the `Screen` trait (see existing modules for the flat-state pattern), or write a `RunSpec` builder for a one-shot command.
2. Register the module in `src/screens/mod.rs`.
3. Add an `ActionDef` row to the right category in `src/screens/registry.rs`.

## Conventions

- **Styling flows through `src/widgets.rs`** — screens receive key events through `Screen`, and shared styling helpers honor `NO_COLOR` for colors while retaining emphasis. Please don't hard-code colors or glyphs in feature code.
- **Slow/network queries are background jobs** (`sys::Job::spawn`) so the UI never freezes; drain results in the screen's `poll()`.
- **External commands run in the embedded pane** via `app.queue_ext(ExtCmd::new(...))` — never spawn blocking processes on the UI thread.
- **Log user-visible actions** with `app.log("VERB: message")`, matching the existing wording style (`INSTALL:`, `REMOVE:`, `CACHE:`, …).
- **Transaction controls**: package mutations should use `TransactionSpec` and `PreviewScreen`, which run preflight and preview work in the background. Keep execution blocked while checks are pending or failed.
- **Completion callbacks**: result feedback and `Screen::on_ext_done` are both delivered. Keep workflow state alive until its completion callback, including temporary-file owners.
- **Dry-run mode** blocks queued interactive commands. Guard direct system mutations too; user preferences, favorites, exports, and logging can still write files.
- CI enforces default rustfmt formatting and Clippy with warnings treated as errors. There are no custom rustfmt or Clippy configuration files.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `docs:`, `refactor:`, `chore:` — matching the existing history (e.g. `chore: release v2.0.0`).

## Pull request checklist

Before opening a PR:

- [ ] `cargo check` passes with no warnings
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` passes
- [ ] `cargo test --all` passes
- [ ] `cargo build --release --locked` passes
- [ ] `bash -n install.sh` passes
- [ ] `python3 -m unittest discover -s scripts/tests -v` passes
- [ ] the app still renders legibly with `NO_COLOR=1`
- [ ] new user-facing actions are registered in `src/screens/registry.rs` with a clear description line
- [ ] README (features table / project structure) is updated if the change is user-visible

Open the PR against `main` with a short description of what changed and why. Screenshots are appreciated for UI changes.

## Testing

Tests are colocated in `#[cfg(test)]` modules across the command engine, transaction layer, PTY implementation, mirror modules, and screens. Use ratatui's `TestBackend` for rendering regressions and injected preflight environments for deterministic transaction tests. Test command construction without applying package operations to the development machine.

Check both normal rendering and `NO_COLOR=1`; avoid changing the process environment inside parallel tests. PTY tests require a Linux environment that permits pseudo-terminal creation. The interactive app requires a real terminal; `--help` and `--version` are suitable for non-interactive checks. CI builds on Ubuntu and does not publish release assets.

## Reporting bugs

Open a [GitHub issue](https://github.com/ankur3-101106/pacman-utils/issues) with your `archman --version`, terminal environment, and steps to reproduce. For security issues, please follow [SECURITY.md](SECURITY.md) instead — don't open a public issue.

By participating in this project you agree to abide by the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

archman is licensed under **GPL-2.0**. By contributing, you agree that your contributions will be licensed under the same license.
