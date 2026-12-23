// ──────────────────────────────────────────────────────────────────────
// registry.rs — Declarative category → action table
//
// The whole user-facing surface of archman is described here, linutil
// style: categories hold flat lists of actions; an action either opens
// a focused screen or runs commands directly (optionally behind a
// confirmation prompt). Adding a feature = adding a row here plus its
// module.
// ──────────────────────────────────────────────────────────────────────

use crate::app::{App, ExtCmd, Screen};

/// What happens when the user presses enter on an action.
pub enum Launch {
    /// Opens an interactive flow.
    Screen(fn(&App) -> Box<dyn Screen>),
    /// Runs right away (after its confirmation prompt, if any).
    Run(RunSpec),
}

#[derive(Clone, Copy)]
pub struct RunSpec {
    /// Tag routed back through [`App`] for toasts/logs.
    pub tag: &'static str,
    /// Some(prompt) → ask before running; `danger` styles the dialog.
    pub confirm: fn(&App) -> Option<String>,
    pub danger: bool,
    /// Queues commands / performs the action.
    pub build: fn(&mut App),
    pub ok_msg: &'static str,
    pub fail_msg: &'static str,
    pub done_log: &'static str,
}

pub struct ActionDef {
    pub label: &'static str,
    /// One-liner shown in the description pane.
    pub desc: &'static str,
    pub launch: Launch,
}

pub struct CatDef {
    pub title: &'static str,
    pub actions: &'static [ActionDef],
}

// ── Confirmation helpers ────────────────────────────────────────────

fn no_confirm(_: &App) -> Option<String> {
    None
}

fn confirm_install_brew(app: &App) -> Option<String> {
    app.settings()
        .is_true("CONFIRM_ACTIONS")
        .then(|| "Install Homebrew (brew) package manager for Linux?".to_string())
}

fn confirm_uninstall_brew(app: &App) -> Option<String> {
    app.settings()
        .is_true("CONFIRM_ACTIONS")
        .then(|| "Uninstall Homebrew (brew) package manager from Linux?".to_string())
}

// ── Run builders ────────────────────────────────────────────────────

fn preview_transaction(app: &mut App, tx: crate::tx::TransactionSpec) {
    let screen = super::preview::PreviewScreen::from_app(tx, app);
    app.push(Box::new(screen));
}

fn build_db_sy(app: &mut App) {
    preview_transaction(
        app,
        crate::tx::TransactionSpec::refresh_db(app.settings(), false),
    );
}

fn build_db_syy(app: &mut App) {
    preview_transaction(
        app,
        crate::tx::TransactionSpec::refresh_db(app.settings(), true),
    );
}

fn build_upgrade_pacman(app: &mut App) {
    preview_transaction(
        app,
        crate::tx::TransactionSpec::upgrade_pacman(app.settings()),
    );
}

fn build_upgrade_aur(app: &mut App) {
    if let Some(helper) = app.aur_helper() {
        preview_transaction(
            app,
            crate::tx::TransactionSpec::upgrade_aur(app.settings(), &helper),
        );
    } else {
        app.toast(
            "No AUR helper found. Install yay or paru (Settings ▸ Dependency Check).",
            crate::widgets::Sev::Error,
        );
    }
}

fn build_cache_keep(app: &mut App) {
    preview_transaction(
        app,
        crate::tx::TransactionSpec::retain_cache(app.settings()),
    );
}

fn build_cache_sc(app: &mut App) {
    preview_transaction(
        app,
        crate::tx::TransactionSpec::clean_cache(app.settings(), false),
    );
}

fn build_cache_scc(app: &mut App) {
    preview_transaction(
        app,
        crate::tx::TransactionSpec::clean_cache(app.settings(), true),
    );
}

pub fn install_brew(app: &mut App) {
    app.log("EXTRAS: Installing Homebrew");
    let script = r#"set -e
echo "==> [1/3] Ensuring required base build dependencies are installed..."
sudo pacman -S --needed "$@" base-devel procps-ng curl git file

echo "==> [2/3] Installing Homebrew..."
installer="$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
[[ -n "$installer" ]]
if (( $# > 0 )); then
    export NONINTERACTIVE=1
else
    unset NONINTERACTIVE
fi
/bin/bash -c "$installer"

echo "==> [3/3] Setting up shell environment and PATH integration..."
BREW_BIN=""
if [ -x "/home/linuxbrew/.linuxbrew/bin/brew" ]; then
    BREW_BIN="/home/linuxbrew/.linuxbrew/bin/brew"
elif [ -x "$HOME/.linuxbrew/bin/brew" ]; then
    BREW_BIN="$HOME/.linuxbrew/bin/brew"
fi

if [ -n "$BREW_BIN" ]; then
    printf -v BREW_QUOTED '%q' "$BREW_BIN"
    SHELLENV_CMD="eval \"\$($BREW_QUOTED shellenv)\""

    if [ -f "$HOME/.bashrc" ] && ! grep -Fq "brew shellenv" "$HOME/.bashrc"; then
        printf '\n# >>> archman Homebrew >>>\n%s\n# <<< archman Homebrew <<<\n' "$SHELLENV_CMD" >> "$HOME/.bashrc"
        echo "    Added Homebrew shellenv to ~/.bashrc"
    fi

    if [ -f "$HOME/.zshrc" ] && ! grep -Fq "brew shellenv" "$HOME/.zshrc"; then
        printf '\n# >>> archman Homebrew >>>\n%s\n# <<< archman Homebrew <<<\n' "$SHELLENV_CMD" >> "$HOME/.zshrc"
        echo "    Added Homebrew shellenv to ~/.zshrc"
    fi

    if [ ! -e "/usr/local/bin/brew" ] && [ ! -L "/usr/local/bin/brew" ]; then
        sudo ln -s "$BREW_BIN" /usr/local/bin/brew
    fi

    echo "==> Verifying Homebrew installation..."
    eval "$("$BREW_BIN" shellenv)"
    "$BREW_BIN" --version
else
    echo "ERROR: Homebrew installer completed but brew was not found." >&2
    exit 1
fi

echo "==> Homebrew installation finished successfully!"
"#;
    app.queue_ext(
        ExtCmd::new(
            "run-install-brew",
            "bash",
            &super::native_script_args(app.settings(), script),
        )
        .note("Install Homebrew (brew)")
        .result(
            "Homebrew installed successfully!",
            "Homebrew installation failed.",
            "EXTRAS: Homebrew installed",
        ),
    );
}

fn build_install_brew(app: &mut App) {
    install_brew(app);
}

pub fn uninstall_brew(app: &mut App) {
    app.log("EXTRAS: Uninstalling Homebrew");
    let script = r#"set -e
echo "==> [1/3] Running official Homebrew uninstaller..."
uninstaller="$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/uninstall.sh)"
[[ -n "$uninstaller" ]]
if (( $# > 0 )); then
    NONINTERACTIVE=1 /bin/bash -c "$uninstaller" -- --force
else
    unset NONINTERACTIVE
    /bin/bash -c "$uninstaller"
fi

# A cancelled or incomplete uninstall must not remove configuration or report success.
if [[ -x /home/linuxbrew/.linuxbrew/bin/brew || -x "$HOME/.linuxbrew/bin/brew" ]]; then
    echo "ERROR: Homebrew is still installed; cleanup skipped." >&2
    exit 1
fi

echo "==> [2/3] Cleaning up archman shell configuration and matching symlinks..."
for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
    if [[ -f "$rc" ]]; then
        sed -i '/^# >>> archman Homebrew >>>$/,/^# <<< archman Homebrew <<<$/d' "$rc"
    fi
done
if [[ -L /usr/local/bin/brew ]]; then
    brew_link="$(readlink /usr/local/bin/brew)"
    if [[ "$brew_link" == /home/linuxbrew/.linuxbrew/bin/brew || "$brew_link" == "$HOME/.linuxbrew/bin/brew" ]]; then
        sudo rm -- /usr/local/bin/brew
    fi
fi

echo "==> [3/3] Directory cleanup handled by the official Homebrew uninstaller."

echo "==> Homebrew uninstalled successfully!"
"#;
    app.queue_ext(
        ExtCmd::new(
            "run-uninstall-brew",
            "bash",
            &super::native_script_args(app.settings(), script),
        )
        .note("Uninstall Homebrew (brew)")
        .result(
            "Homebrew uninstalled successfully!",
            "Homebrew uninstallation failed.",
            "EXTRAS: Homebrew uninstalled",
        ),
    );
}

fn build_uninstall_brew(app: &mut App) {
    uninstall_brew(app);
}

fn write_list(path: &std::path::Path, names: Vec<String>) -> Result<usize, String> {
    let count = names.len();
    let body = if names.is_empty() {
        String::new()
    } else {
        names.join("\n") + "\n"
    };
    std::fs::write(path, body).map_err(|e| e.to_string())?;
    Ok(count)
}

fn build_export_explicit(app: &mut App) {
    let path = crate::sys::home_path("pkglist-explicit.txt");
    let names = crate::sys::explicit_names();
    match write_list(&path, names) {
        Ok(n) => {
            app.toast(
                format!("Exported {n} explicit packages → {}", path.display()),
                crate::widgets::Sev::Success,
            );
            app.log(&format!(
                "EXPORT: {n} explicit packages to {}",
                path.display()
            ));
        }
        Err(e) => app.toast(format!("Export failed: {e}"), crate::widgets::Sev::Error),
    }
}

fn build_export_aur(app: &mut App) {
    let path = crate::sys::home_path("pkglist-aur.txt");
    let names = crate::sys::foreign_names();
    if names.is_empty() {
        app.toast("No AUR packages found.", crate::widgets::Sev::Warn);
        return;
    }
    match write_list(&path, names) {
        Ok(n) => {
            app.toast(
                format!("Exported {n} AUR packages → {}", path.display()),
                crate::widgets::Sev::Success,
            );
            app.log(&format!("EXPORT: {n} AUR packages to {}", path.display()));
        }
        Err(e) => app.toast(format!("Export failed: {e}"), crate::widgets::Sev::Error),
    }
}

fn build_export_all(app: &mut App) {
    let exp = crate::sys::home_path("pkglist-explicit.txt");
    let aur = crate::sys::home_path("pkglist-aur.txt");
    let r1 = write_list(&exp, crate::sys::explicit_names());
    let r2 = write_list(&aur, crate::sys::foreign_names());
    match (r1, r2) {
        (Ok(a), Ok(b)) => {
            app.toast(
                format!(
                    "Exported: official {a} → {}; AUR {b} → {}",
                    exp.display(),
                    aur.display()
                ),
                crate::widgets::Sev::Success,
            );
            app.log(&format!("EXPORT: {a} official + {b} AUR packages"));
        }
        _ => app.toast("Export failed.", crate::widgets::Sev::Error),
    }
}

// ── Screen openers ──────────────────────────────────────────────────

mod open {
    use super::*;
    use crate::screens::*;

    pub fn install(app: &App) -> Box<dyn Screen> {
        Box::new(install::InstallScreen::new(app))
    }
    pub fn install_file(_: &App) -> Box<dyn Screen> {
        Box::new(localinstall::LocalInstallScreen::new())
    }
    pub fn search(app: &App) -> Box<dyn Screen> {
        Box::new(search::SearchScreen::new(app))
    }
    pub fn remove(_: &App) -> Box<dyn Screen> {
        Box::new(remove::RemoveScreen::new())
    }
    pub fn browse_installed(_: &App) -> Box<dyn Screen> {
        packages::BrowsePackagesScreen::new(false)
    }
    pub fn browse_explicit(_: &App) -> Box<dyn Screen> {
        packages::BrowsePackagesScreen::new(true)
    }
    pub fn files_pick(_: &App) -> Box<dyn Screen> {
        packages::FilesPickScreen::new()
    }
    pub fn owner_query(_: &App) -> Box<dyn Screen> {
        packages::OwnerQueryScreen::new()
    }
    pub fn pkg_info(_: &App) -> Box<dyn Screen> {
        packages::InfoQueryScreen::new()
    }
    pub fn history(_: &App) -> Box<dyn Screen> {
        packages::history_viewer()
    }
    pub fn txn_log(_: &App) -> Box<dyn Screen> {
        packages::TransactionLogScreen::new()
    }
    pub fn reinstall(_: &App) -> Box<dyn Screen> {
        packages::ReinstallPickScreen::new()
    }
    pub fn orphans(_: &App) -> Box<dyn Screen> {
        packages::OrphansScreen::new()
    }
    pub fn import(_: &App) -> Box<dyn Screen> {
        exportimport::ImportScreen::new()
    }
    pub fn updates(_: &App) -> Box<dyn Screen> {
        Box::new(update::UpdateScreen::new())
    }
    pub fn lockfile(_: &App) -> Box<dyn Screen> {
        Box::new(lockfile::LockfileScreen::new())
    }
    pub fn mirrors(app: &App) -> Box<dyn Screen> {
        Box::new(mirrors::MirrorsScreen::new(app))
    }
    #[allow(dead_code)]
    pub fn repos(app: &App) -> Box<dyn Screen> {
        Box::new(repos::ReposScreen::new(app, repos::RepoMode::Manage))
    }
    #[allow(dead_code)]
    pub fn add_repos(app: &App) -> Box<dyn Screen> {
        Box::new(repos::ReposScreen::new(app, repos::RepoMode::Add))
    }
    #[allow(dead_code)]
    pub fn remove_repos(app: &App) -> Box<dyn Screen> {
        Box::new(repos::ReposScreen::new(app, repos::RepoMode::Remove))
    }
    pub fn sysinfo(app: &App) -> Box<dyn Screen> {
        info::InfoScreen::new_with_app(app)
    }
    pub fn dep_check(app: &App) -> Box<dyn Screen> {
        settingsscr::DepsCheckScreen::new(app)
    }
    pub fn favorites(_: &App) -> Box<dyn Screen> {
        Box::new(favorites::FavoritesScreen::new())
    }
    pub fn groups(_: &App) -> Box<dyn Screen> {
        Box::new(groups::GroupsScreen::new())
    }
    pub fn settings(app: &App) -> Box<dyn Screen> {
        settingsscr::SettingsScreen::new(app)
    }
}

// ── The table ───────────────────────────────────────────────────────

macro_rules! run_spec {
    ($tag:expr, $confirm:expr, $danger:expr, $build:expr, $ok:expr, $fail:expr, $log:expr) => {
        RunSpec {
            tag: $tag,
            confirm: $confirm,
            danger: $danger,
            build: $build,
            ok_msg: $ok,
            fail_msg: $fail,
            done_log: $log,
        }
    };
}

// The `run = …` arm MUST come first: otherwise `$open:expr` happily
// parses `run = run_spec!(…)` as an assignment expression.
macro_rules! action {
    ($label:expr, $desc:expr, run = $spec:expr) => {
        ActionDef {
            label: $label,
            desc: $desc,
            launch: Launch::Run($spec),
        }
    };
    ($label:expr, $desc:expr, $open:expr) => {
        ActionDef {
            label: $label,
            desc: $desc,
            launch: Launch::Screen($open),
        }
    };
}

pub static PACKAGES: [ActionDef; 16] = [
    action!(
        "Install Package",
        "Fuzzy-search every repository and AUR package, review details, install.",
        open::install
    ),
    action!(
        "Install from File",
        "Install an AppImage or native Arch package file. Generic archives are unsupported.",
        open::install_file
    ),
    action!(
        "Search Packages",
        "Search official repos and the AUR, then jump straight into installing.",
        open::search
    ),
    action!(
        "Remove Package",
        "Uninstall an explicitly installed package (-R, -Rs or -Rns).",
        open::remove
    ),
    action!(
        "Browse Installed Packages",
        "Browse everything installed and inspect full package details.",
        open::browse_installed
    ),
    action!(
        "Browse Explicit Packages",
        "Browse only the packages you deliberately installed.",
        open::browse_explicit
    ),
    action!(
        "Files Owned by Package",
        "List every file that belongs to an installed package.",
        open::files_pick
    ),
    action!(
        "Which Package Owns a File?",
        "Trace an absolute path back to the package that installed it.",
        open::owner_query
    ),
    action!(
        "Package Info Lookup",
        "Detailed information for any package — local database, repos or AUR.",
        open::pkg_info
    ),
    action!(
        "Installation History",
        "Recent installed / upgraded / removed events from pacman.log.",
        open::history
    ),
    action!(
        "Transaction Log Viewer",
        "Browse pacman.log filtered by installs, upgrades, removals or errors.",
        open::txn_log
    ),
    action!(
        "Reinstall Package",
        "Force-reinstall a package, overwriting any modified files.",
        open::reinstall
    ),
    action!(
        "Remove Orphan Packages",
        "Detect dependencies no longer needed and remove them all.",
        open::orphans
    ),
    action!(
        "Export Explicit List",
        "Write native package names to ~/pkglist-explicit.txt for backups.",
        run = run_spec!(
            "run-export-explicit",
            no_confirm,
            false,
            build_export_explicit,
            "Explicit list exported.",
            "Export failed.",
            "EXPORT: explicit list"
        )
    ),
    action!(
        "Export AUR List",
        "Write foreign (AUR) package names to ~/pkglist-aur.txt.",
        run = run_spec!(
            "run-export-aur",
            no_confirm,
            false,
            build_export_aur,
            "AUR list exported.",
            "Export failed.",
            "EXPORT: AUR list"
        )
    ),
    action!(
        "Export All Lists",
        "Write both backup lists (~/pkglist-explicit.txt and ~/pkglist-aur.txt).",
        run = run_spec!(
            "run-export-all",
            no_confirm,
            false,
            build_export_all,
            "Package lists exported.",
            "Export failed.",
            "EXPORT: all lists"
        )
    ),
];

pub static SYSTEM: [ActionDef; 5] = [
    action!(
        "Check for Updates",
        "List available updates and pick a database refresh or full upgrade.",
        open::updates
    ),
    action!(
        "Refresh Databases (-Sy)",
        "Sync package databases from the mirrors.",
        run = run_spec!(
            "run-db-sy",
            no_confirm,
            false,
            build_db_sy,
            "Package databases refreshed!",
            "Database refresh failed.",
            "UPDATE: database refresh finished"
        )
    ),
    action!(
        "Force Refresh Databases (-Syy)",
        "Re-download databases even if they look up to date.",
        run = run_spec!(
            "run-db-syy",
            no_confirm,
            false,
            build_db_syy,
            "Package databases force refreshed!",
            "Force refresh failed.",
            "UPDATE: force refresh finished"
        )
    ),
    action!(
        "Full System Upgrade (pacman)",
        "pacman -Syu — every official package brought up to date.",
        run = run_spec!(
            "run-upgrade",
            no_confirm,
            false,
            build_upgrade_pacman,
            "System upgrade complete!",
            "System upgrade failed.",
            "UPDATE: pacman upgrade finished"
        )
    ),
    action!(
        "Full Upgrade incl. AUR (yay/paru)",
        "Upgrade official repos and AUR packages in one go.",
        run = run_spec!(
            "run-upgrade-aur",
            no_confirm,
            false,
            build_upgrade_aur,
            "Full upgrade complete!",
            "Upgrade failed.",
            "UPDATE: AUR upgrade finished"
        )
    ),
];

pub static MAINTENANCE: [ActionDef; 4] = [
    action!(
        "Clean Package Cache (keep recent)",
        "Keep only the newest N versions of each package (paccache -rkN).",
        run = run_spec!(
            "run-cache-keep",
            no_confirm,
            false,
            build_cache_keep,
            "Cache cleaned!",
            "Cache cleaning failed.",
            "CACHE: paccache finished"
        )
    ),
    action!(
        "Remove Uninstalled Caches (-Sc)",
        "Drop cached packages that are no longer installed.",
        run = run_spec!(
            "run-cache-sc",
            no_confirm,
            false,
            build_cache_sc,
            "Cache cleaned!",
            "Cache cleaning failed.",
            "CACHE: -Sc finished"
        )
    ),
    action!(
        "Wipe ENTIRE Cache (-Scc)",
        "Delete every cached package archive. Frees the most space.",
        run = run_spec!(
            "run-cache-scc",
            no_confirm,
            true,
            build_cache_scc,
            "Cache wiped!",
            "Cache wipe failed.",
            "CACHE: -Scc finished"
        )
    ),
    action!(
        "Remove Pacman Lockfile",
        "Inspect /var/lib/pacman/db.lck and remove it safely.",
        open::lockfile
    ),
];

pub static MIRRORS: [ActionDef; 1] = [action!(
    "Mirror Management",
    "Discover, rank, benchmark, and back up mirrorlists, and manage repository configurations across distributions.",
    open::mirrors
)];

pub static INFORMATION: [ActionDef; 2] = [
    action!(
        "System Dashboard",
        "Hostname, kernel, uptime, package counts, cache size, disk usage.",
        open::sysinfo
    ),
    action!(
        "Dependency Check",
        "Report optional tools (reflector, pacman-contrib, AUR helper) and offer installs.",
        open::dep_check
    ),
];

pub static EXTRAS: [ActionDef; 5] = [
    action!(
        "Favorite Packages",
        "Manage your favorite list and bulk-install it on fresh systems.",
        open::favorites
    ),
    action!(
        "Package Groups",
        "Curated setups: GNOME, KDE, Hyprland, dev tools, gaming, fonts…",
        open::groups
    ),
    action!(
        "Import Package List",
        "Install packages from a pkglist text file via pacman or your AUR helper.",
        open::import
    ),
    action!(
        "Install Homebrew (brew)",
        "Install Homebrew package manager for Linux and set up shell integration.",
        run = run_spec!(
            "run-install-brew",
            confirm_install_brew,
            false,
            build_install_brew,
            "Homebrew installed successfully!",
            "Homebrew installation failed.",
            "EXTRAS: Homebrew installed"
        )
    ),
    action!(
        "Uninstall Homebrew (brew)",
        "Uninstall Homebrew package manager and clean up shell configurations.",
        run = run_spec!(
            "run-uninstall-brew",
            confirm_uninstall_brew,
            false,
            build_uninstall_brew,
            "Homebrew uninstalled successfully!",
            "Homebrew uninstallation failed.",
            "EXTRAS: Homebrew uninstalled"
        )
    ),
];

pub static SETTINGS: [ActionDef; 1] = [action!(
    "Settings",
    "AUR helper, dry-run mode, confirmations, logging, cache retention.",
    open::settings
)];

pub static CATEGORIES: [CatDef; 7] = [
    CatDef {
        title: "📦 Packages",
        actions: &PACKAGES,
    },
    CatDef {
        title: "⬆  System",
        actions: &SYSTEM,
    },
    CatDef {
        title: "🧹 Maintenance",
        actions: &MAINTENANCE,
    },
    CatDef {
        title: "🌍 Mirror Management",
        actions: &MIRRORS,
    },
    CatDef {
        title: "📊 Information",
        actions: &INFORMATION,
    },
    CatDef {
        title: "⭐ Extras",
        actions: &EXTRAS,
    },
    CatDef {
        title: "⚙  Settings",
        actions: &SETTINGS,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_mutations_use_previews_and_respect_dry_run() {
        let actions = SYSTEM[1..4].iter().chain(MAINTENANCE[..3].iter());
        for action in actions {
            for confirm in ["true", "false"] {
                let mut app = App::new();
                app.set_preflight_env(crate::tx::PreflightEnv::mock());
                app.settings_mut().set("DRY_RUN", "true");
                app.settings_mut().set("CONFIRM_ACTIONS", confirm);
                let Launch::Run(spec) = &action.launch else {
                    panic!("expected action")
                };
                assert!((spec.confirm)(&app).is_none());
                (spec.build)(&mut app);
                assert_eq!(
                    app.screen_count(),
                    2,
                    "{} must open a preview",
                    action.label
                );
                assert_eq!(app.pending_len(), 0);
                app.wait_for_idle();
                app.on_key(crossterm::event::KeyEvent::from(
                    crossterm::event::KeyCode::Enter,
                ));
                assert_eq!(app.pending_len(), 0, "{} executed in dry run", action.label);
                assert!(!app.has_modal());
                assert_eq!(app.screen_count(), 1);
            }
        }
    }

    #[test]
    fn dashboard_actions_cannot_bypass_preflight() {
        for action in SYSTEM[1..4].iter().chain(MAINTENANCE[..3].iter()) {
            let mut app = App::new();
            let mut env = crate::tx::PreflightEnv::mock();
            env.lock_exists = true;
            app.set_preflight_env(env);
            app.settings_mut().set("DRY_RUN", "false");
            app.settings_mut().set("CONFIRM_ACTIONS", "false");
            let Launch::Run(spec) = &action.launch else {
                panic!("expected action")
            };
            (spec.build)(&mut app);
            app.wait_for_idle();
            app.on_key(crossterm::event::KeyEvent::from(
                crossterm::event::KeyCode::Enter,
            ));
            assert_eq!(app.pending_len(), 0);
            assert_eq!(app.screen_count(), 2, "blocked preview must remain open");
        }
    }

    #[test]
    fn test_mirrors_actions_include_repos() {
        assert_eq!(MIRRORS.len(), 1);
        assert_eq!(MIRRORS[0].label, "Mirror Management");
    }

    #[test]
    fn test_extras_actions_include_brew() {
        assert_eq!(EXTRAS.len(), 5);
        assert_eq!(EXTRAS[3].label, "Install Homebrew (brew)");
        assert_eq!(EXTRAS[4].label, "Uninstall Homebrew (brew)");
    }

    #[test]
    fn test_categories_count_and_titles() {
        assert_eq!(CATEGORIES.len(), 7);
        assert_eq!(CATEGORIES[3].title, "🌍 Mirror Management");
        assert_eq!(CATEGORIES[5].title, "⭐ Extras");
    }
}
