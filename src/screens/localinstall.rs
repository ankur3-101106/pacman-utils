//! Select a prebuilt local application file and hand off to transaction preview.

use std::path::PathBuf;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    layout::Rect,
    text::Line,
    widgets::{Paragraph, Wrap},
    Frame,
};

use crate::{
    app::{App, Screen},
    local::{self, FileKind, LocalFile},
    sys::Job,
    widgets::{self, Sev},
};

pub struct LocalInstallScreen {
    asked: bool,
    file: Option<LocalFile>,
    inspection: Option<Job<Result<LocalFile, String>>>,
    error: Option<String>,
    desktop: bool,
}

impl LocalInstallScreen {
    pub fn new() -> Self {
        Self {
            asked: false,
            file: None,
            inspection: None,
            error: None,
            desktop: true,
        }
    }

    fn ask_path(&mut self, app: &mut App) {
        app.cancel_file_picker();
        self.asked = true;
        app.ask_input("Path to .AppImage or native Arch .pkg.tar.* file (~/ supported):");
    }

    fn choose_file(&mut self, app: &mut App) {
        self.asked = true;
        if !crate::sys::has_bin("fzf") {
            app.toast(
                "fzf file picker unavailable; using manual path entry.",
                Sev::Info,
            );
            self.ask_path(app);
            return;
        }
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let cwd = std::env::current_dir().unwrap_or_default();
        match crate::filepicker::FilePicker::for_user(&home, &cwd) {
            Ok(picker) => app.queue_file_picker(picker),
            Err(error) => {
                app.toast(error, Sev::Error);
                self.ask_path(app);
            }
        }
    }

    fn inspect(&mut self, path: PathBuf) {
        self.file = None;
        self.error = None;
        self.inspection = Some(Job::spawn("Checking local application file", move || {
            local::inspect_file(&path)
        }));
    }
}

impl Screen for LocalInstallScreen {
    fn poll(&mut self, app: &mut App) {
        if !self.asked && !app.modal_open() {
            self.choose_file(app);
        }
        if let Some(result) = self.inspection.as_mut().and_then(Job::poll) {
            self.inspection = None;
            match result {
                Ok(file) => {
                    self.file = Some(file);
                    self.error = None;
                }
                Err(error) => {
                    app.toast(&error, Sev::Error);
                    self.error = Some(error);
                }
            }
        }
    }

    fn busy(&self) -> Option<(String, Instant)> {
        self.inspection
            .as_ref()
            .map(|job| (job.label.clone(), job.started))
    }

    fn on_input(&mut self, app: &mut App, value: String) {
        if value.trim().is_empty() {
            app.pop();
            return;
        }
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let path = local::expand_path(&value, &home);
        self.inspect(path);
    }

    fn on_file_selected(&mut self, app: &mut App, result: Result<Option<PathBuf>, String>) {
        self.asked = true;
        match result {
            Ok(Some(path)) => self.inspect(path),
            Ok(None) => app.toast(
                "No file selected. Press f to browse or m to enter a path.",
                Sev::Info,
            ),
            Err(error) => {
                app.toast(error, Sev::Error);
                self.ask_path(app);
            }
        }
    }

    fn handle_key(&mut self, app: &mut App, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.pop(),
            KeyCode::Char('p' | 'f') if self.inspection.is_none() => self.choose_file(app),
            KeyCode::Char('m') if self.inspection.is_none() => self.ask_path(app),
            KeyCode::Char('d')
                if self
                    .file
                    .as_ref()
                    .is_some_and(|f| f.kind == FileKind::AppImage) =>
            {
                self.desktop = !self.desktop;
            }
            KeyCode::Enter if self.inspection.is_none() => {
                if let Some(file) = &self.file {
                    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
                    match file.transaction(app.settings(), &home, self.desktop) {
                        Ok(tx) => {
                            let screen = super::preview::PreviewScreen::from_app(tx, app);
                            app.push(Box::new(screen));
                        }
                        Err(error) => app.toast(error, Sev::Error),
                    }
                } else {
                    self.choose_file(app);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, f: &mut Frame<'_>, area: Rect) {
        let block = widgets::panel(" Install from File ");
        let inner = block.inner(area);
        f.render_widget(block, area);
        let mut lines = vec![
            Line::from("Supported: .AppImage and native Arch .pkg.tar.* packages."),
            Line::from("Generic archives and source builds are not supported."),
            Line::from(""),
        ];
        if let Some(file) = &self.file {
            lines.push(Line::from(format!("File: {}", file.path.display())));
            lines.push(Line::from(format!(
                "Size: {}",
                crate::tx::format_bytes(file.size)
            )));
            match file.kind {
                FileKind::AppImage => {
                    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
                    lines.push(Line::from("Type: AppImage (user installation, no sudo)"));
                    lines.push(Line::from(format!(
                        "Destination: {}",
                        file.appimage_destination(&home).display()
                    )));
                    lines.push(Line::from(format!(
                        "Desktop launcher: {} (d toggles)",
                        if self.desktop { "enabled" } else { "disabled" }
                    )));
                    lines.push(Line::from(
                        "The AppImage will be copied and made executable; it will not be launched.",
                    ));
                }
                FileKind::ArchPackage => {
                    lines.push(Line::from("Type: native Arch package (pacman -U)"));
                    lines.push(Line::from("Pacman will validate the package and resolve dependencies in the next preview."));
                }
            }
            lines.push(Line::from(""));
            lines.push(Line::from(
                "Enter: review transaction    f: browse files    m: enter path",
            ));
        } else if let Some(error) = &self.error {
            lines.push(Line::from(widgets::span(error, widgets::danger())));
            lines.push(Line::from("Press f to browse files or m to enter a path."));
        } else {
            lines.push(Line::from(
                "Choose a local application file to review its installation.",
            ));
            lines.push(Line::from(
                "f: browse supported files with fzf    m: enter path",
            ));
            lines.push(Line::from(
                "Searches home/current directories; skips hidden and build directories.",
            ));
        }
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    }

    fn help_hints(&self) -> Vec<&'static str> {
        if self
            .file
            .as_ref()
            .is_some_and(|f| f.kind == FileKind::AppImage)
        {
            vec![
                "enter preview",
                "d desktop launcher",
                "f browse files",
                "m enter path",
                "esc back",
            ]
        } else {
            vec![
                "enter preview",
                "f browse files",
                "m enter path",
                "esc back",
            ]
        }
    }

    fn on_ext_done(&mut self, app: &mut App, tag: &str, ok: bool) {
        if ok && matches!(tag, "install-appimage" | "install-local-package") {
            app.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::tests::Fixture;

    #[test]
    fn picker_selection_is_inspected_and_cancellation_preserves_previous_selection() {
        let fixture = Fixture::new();
        let file = fixture.appimage("literal $file with spaces.AppImage");
        let mut app = App::new();
        let mut screen = LocalInstallScreen::new();
        screen.on_file_selected(&mut app, Ok(Some(file.path.clone())));
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        while screen.busy().is_some() {
            screen.poll(&mut app);
            assert!(Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(screen.file.as_ref().unwrap().path, file.path);
        screen.on_file_selected(&mut app, Ok(None));
        assert_eq!(screen.file.as_ref().unwrap().path, file.path);
        assert!(!app.has_modal());
        assert_eq!(app.pending_len(), 0);
        screen.on_file_selected(&mut app, Err("fzf startup failed".into()));
        assert!(app.modal_prompt().unwrap().contains("Path to .AppImage"));
    }

    fn select_file(app: &mut App, path: &std::path::Path) {
        let mut screen = LocalInstallScreen::new();
        screen.asked = true; // Explicitly test the manual fallback, independent of installed fzf.
        app.push(Box::new(screen));
        app.on_key(KeyEvent::from(KeyCode::Char('m')));
        assert!(app.modal_prompt().unwrap().contains("Path to .AppImage"));
        for c in path.to_str().unwrap().chars() {
            app.on_key(KeyEvent::from(KeyCode::Char(c)));
        }
        app.on_key(KeyEvent::from(KeyCode::Enter));
        app.wait_for_idle();
    }

    #[test]
    fn appimage_flow_preserves_confirmation_and_dry_run_controls() {
        let fixture = Fixture::new();
        let file = fixture.appimage("Example app.AppImage");
        for dry_run in [true, false] {
            for confirm in [true, false] {
                let mut app = App::new();
                app.set_preflight_env(crate::tx::PreflightEnv::mock());
                app.settings_mut().set("DRY_RUN", dry_run.to_string());
                app.settings_mut()
                    .set("CONFIRM_ACTIONS", confirm.to_string());
                select_file(&mut app, &file.path);
                app.on_key(KeyEvent::from(KeyCode::Char('d'))); // disable launcher
                app.on_key(KeyEvent::from(KeyCode::Enter));
                assert_eq!(app.screen_count(), 3);
                app.wait_for_idle();
                app.on_key(KeyEvent::from(KeyCode::Enter));
                if dry_run {
                    assert_eq!(app.pending_len(), 0);
                    assert!(!app.has_modal());
                } else {
                    assert_eq!(app.has_modal(), confirm);
                    if confirm {
                        app.on_key(KeyEvent::from(KeyCode::Char('y')));
                    }
                    let queued = app.pending_cmd().unwrap();
                    assert_eq!(queued.tag, "install-appimage");
                    assert_eq!(queued.program, "sh");
                    assert!(queued.args[5].is_empty(), "launcher was disabled");
                }
            }
        }
    }

    #[test]
    fn unsupported_archive_and_cancel_do_not_queue_commands() {
        let fixture = Fixture::new();
        let path = fixture.0.join("source.tar.gz");
        std::fs::write(&path, "archive").unwrap();
        let mut app = App::new();
        select_file(&mut app, &path);
        app.on_key(KeyEvent::from(KeyCode::Enter));
        assert_eq!(app.screen_count(), 2);
        assert_eq!(app.pending_len(), 0);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
        let mut screen = LocalInstallScreen::new();
        screen.error = Some("Unsupported file".into());
        terminal.draw(|f| screen.draw(f, f.area())).unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("Unsupported file"));
        // Enter above reopens the picker; close that overlay before using m.
        app.on_key(KeyEvent::from(KeyCode::Esc));
        app.on_key(KeyEvent::from(KeyCode::Char('m')));
        app.on_key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(app.pending_len(), 0);
        assert_eq!(app.screen_count(), 1);
    }
}
