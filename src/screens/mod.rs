// ──────────────────────────────────────────────────────────────────────
// screens/mod.rs — one module per archman feature, mirroring lib/*.sh
// ──────────────────────────────────────────────────────────────────────

pub mod exportimport;
pub mod favorites;
pub mod groups;
pub mod home;
pub mod info;
pub mod install;
pub mod localinstall;
pub mod lockfile;
pub mod mirrors;
pub mod packages;
pub mod preview;
pub mod registry;
pub mod remove;
pub mod repos;
pub mod runpane;
pub mod search;
pub mod settingsscr;
pub mod update;
pub mod viewer;

pub use home::HomeScreen;
pub use preview::PreviewScreen;

use ratatui::style::Style;
use ratatui::text::Span;

/// Render selected `pacman -Si` / `-Qi` fields as aligned kv lines,
/// mirroring the grep-filtered display from the bash UI. An empty
/// `fields` slice renders every keyed line.
pub fn info_lines(raw: &str, fields: &[&str]) -> Vec<Vec<Span<'static>>> {
    let mut out = Vec::new();
    for line in raw.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if key.is_empty() {
                continue;
            }
            if fields.is_empty() || fields.contains(&key) {
                out.push(vec![
                    crate::widgets::span(format!("  {key:<18}"), crate::widgets::accent_bold()),
                    Span::styled(value.trim().to_string(), Style::new()),
                ]);
            }
        }
    }
    out
}

/// Helper: owned arg vector from literals.
pub fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

/// Pass native package-manager flags as positional arguments to embedded scripts.
/// Scripts forward "$@" to pacman without interpolating shell source.
pub fn native_script_args(settings: &crate::settings::Settings, script: &str) -> Vec<String> {
    let mut out = args(&["-c", script, "archman"]);
    if !settings.is_true("NATIVE_CONFIRM") {
        out.push("--noconfirm".to_string());
    }
    out
}

#[cfg(test)]
mod installer_tests {
    use super::*;
    use crate::app::App;

    #[test]
    fn installers_honor_native_confirmation() {
        let installers: [fn(&mut App); 8] = [
            registry::install_brew,
            registry::uninstall_brew,
            mirrors::enable_chaotic_aur,
            mirrors::enable_cachyos,
            mirrors::enable_blackarch,
            mirrors::remove_chaotic_aur,
            mirrors::remove_cachyos,
            mirrors::remove_blackarch,
        ];
        for native_confirm in [true, false] {
            for install in installers {
                let mut app = App::new();
                app.settings_mut().set("DRY_RUN", "false");
                app.settings_mut()
                    .set("NATIVE_CONFIRM", native_confirm.to_string());
                install(&mut app);
                let command = app.pending_cmd().expect("installer queued");
                assert_eq!(
                    command.args.last().unwrap(),
                    if native_confirm {
                        "archman"
                    } else {
                        "--noconfirm"
                    }
                );
                let source = &command.args[if command.program == "sudo" { 2 } else { 1 }];
                assert!(
                    !source.contains("--noconfirm"),
                    "flags must be positional arguments"
                );
            }
        }
    }
}
