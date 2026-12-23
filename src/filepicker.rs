//! A centered file-selection overlay using fzf's non-interactive matching mode.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Layout},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
    Frame,
};

use crate::{sys::Job, widgets};

#[derive(Default)]
struct Scan {
    files: Vec<PathBuf>,
    unreadable: usize,
}

type FilterJob = (String, Job<Result<Vec<usize>, String>>);

pub struct FilePicker {
    roots: Vec<PathBuf>,
    scan: Option<Job<Scan>>,
    cancel: Arc<AtomicBool>,
    files: Arc<Vec<PathBuf>>,
    unreadable: usize,
    query: String,
    applied_query: Option<String>,
    filter: Option<FilterJob>,
    matches: Vec<usize>,
    selected: usize,
    error: Option<String>,
}

impl Drop for FilePicker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl FilePicker {
    pub fn for_user(home: &Path, cwd: &Path) -> Result<Self, String> {
        let mut roots: Vec<PathBuf> = Vec::new();
        for path in [home, cwd] {
            if !path.is_absolute() || !path.is_dir() {
                continue;
            }
            let path = path.canonicalize().map_err(|e| e.to_string())?;
            if path == Path::new("/") {
                continue;
            }
            if !roots.iter().any(|root| path.starts_with(root)) {
                roots.retain(|root| !root.starts_with(&path));
                roots.push(path);
            }
        }
        if roots.is_empty() {
            return Err(
                "No searchable directory is available; press m to enter a file path.".into(),
            );
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let scan_roots = roots.clone();
        let scan_cancel = cancel.clone();
        Ok(Self {
            roots,
            scan: Some(Job::spawn("Finding application files", move || {
                scan_files(scan_roots, &scan_cancel)
            })),
            cancel,
            files: Arc::new(Vec::new()),
            unreadable: 0,
            query: String::new(),
            applied_query: None,
            filter: None,
            matches: Vec::new(),
            selected: 0,
            error: None,
        })
    }

    pub fn poll(&mut self) {
        if let Some(scan) = self.scan.as_mut().and_then(Job::poll) {
            self.scan = None;
            self.files = Arc::new(scan.files);
            self.unreadable = scan.unreadable;
        }
        if let Some((query, job)) = self.filter.as_mut() {
            if let Some(result) = job.poll() {
                if *query == self.query {
                    self.applied_query = Some(query.clone());
                    match result {
                        Ok(matches) => self.matches = matches,
                        Err(error) => self.error = Some(error),
                    }
                }
                self.filter = None;
            }
        }
        if self.scan.is_none() && self.applied_query.as_ref() != Some(&self.query) {
            if self.query.is_empty() {
                self.matches = (0..self.files.len()).collect();
                self.applied_query = Some(String::new());
            } else if self.filter.is_none() {
                let query = self.query.clone();
                let files = self.files.clone();
                self.filter = Some((
                    query.clone(),
                    Job::spawn("Matching files", move || match_files(&files, &query)),
                ));
            }
        }
    }

    fn changed_query(&mut self) {
        self.matches.clear();
        self.selected = 0;
        self.error = None;
        self.applied_query = None;
    }

    /// None means keep the popup open; Some(None) means cancellation.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<Option<PathBuf>> {
        if key.code == KeyCode::Esc
            || (key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c'))
        {
            return Some(None);
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('u') {
                self.query.clear();
                self.changed_query();
            }
            return None;
        }
        match key.code {
            KeyCode::Enter => {
                if let Some(&index) = self.matches.get(self.selected) {
                    return Some(Some(self.files[index].clone()));
                }
            }
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab => {
                self.selected = (self.selected + 1).min(self.matches.len().saturating_sub(1))
            }
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(8),
            KeyCode::PageDown => {
                self.selected = (self.selected + 8).min(self.matches.len().saturating_sub(1))
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.matches.len().saturating_sub(1),
            KeyCode::Backspace => {
                self.query.pop();
                self.changed_query();
            }
            KeyCode::Char(c) if !c.is_control() => {
                self.query.push(c);
                self.changed_query();
            }
            _ => {}
        }
        None
    }

    pub fn draw(&mut self, f: &mut Frame<'_>) {
        let area = widgets::centered_rect(70, 60, f.area());
        f.render_widget(Clear, area);
        let block = widgets::panel(" Install from File — fzf picker ");
        let inner = block.inner(area);
        f.render_widget(block, area);
        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);
        f.render_widget(Paragraph::new(format!(" Search: {}▏", self.query)), rows[0]);
        let status = if self.scan.is_some() {
            "Scanning home/current directories… You can type or press Esc.".to_string()
        } else if self.applied_query.as_ref() != Some(&self.query) {
            format!("Matching {} application files…", self.files.len())
        } else {
            format!(
                "{} / {} files · {} search roots · {} unreadable folders",
                self.matches.len(),
                self.files.len(),
                self.roots.len(),
                self.unreadable
            )
        };
        f.render_widget(Paragraph::new(status).style(widgets::dim()), rows[1]);
        let mut lines = Vec::new();
        if let Some(error) = &self.error {
            lines.push(Line::from(widgets::span(
                format!("fzf error: {error}"),
                widgets::danger(),
            )));
            lines.push(Line::from(
                "Esc closes this window; m then opens manual entry.",
            ));
        } else if self.scan.is_none() && self.files.is_empty() {
            lines.push(Line::from(
                "No supported files found in the searched directories.",
            ));
            lines.push(Line::from(
                "Choose an .AppImage or native Arch .pkg.tar.* package.",
            ));
            lines.push(Line::from(
                "Esc closes this window; m then opens manual entry.",
            ));
        } else if self.applied_query.as_ref() == Some(&self.query) && self.matches.is_empty() {
            lines.push(Line::from(
                "No matches. Change the search or press Ctrl+U to clear it.",
            ));
        } else {
            let height = rows[2].height as usize;
            let offset = self.selected.saturating_sub(height.saturating_sub(1));
            for (position, &index) in self.matches.iter().enumerate().skip(offset).take(height) {
                let path = &self.files[index];
                let selected = position == self.selected;
                let name = visible_text(&path.file_name().unwrap_or_default().to_string_lossy());
                let parent =
                    visible_text(&path.parent().unwrap_or(Path::new("")).display().to_string());
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("{} {name}", if selected { "›" } else { " " }),
                        if selected {
                            widgets::selected_style(widgets::ACCENT)
                        } else {
                            widgets::accent()
                        },
                    ),
                    Span::styled(format!("  {parent}"), widgets::dim()),
                ]));
            }
        }
        f.render_widget(Paragraph::new(lines), rows[2]);
        f.render_widget(
            Paragraph::new("↑↓ select · Enter choose · Esc cancel · Ctrl+U clear")
                .style(widgets::dim()),
            rows[3],
        );
    }
}

fn visible_text(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_control() {
                c.escape_default().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}

fn supported(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    name.ends_with(".appimage")
        || crate::local::ARCH_PACKAGE_SUFFIXES
            .iter()
            .any(|suffix| name.ends_with(suffix))
}

fn scan_files(mut directories: Vec<PathBuf>, cancel: &AtomicBool) -> Scan {
    let mut result = Scan::default();
    let mut visited = HashSet::new();
    while let Some(directory) = directories.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let canonical = match directory.canonicalize() {
            Ok(path) => path,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        if canonical == Path::new("/") || !visited.insert(canonical) {
            continue;
        }
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        for entry in entries {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let Ok(entry) = entry else {
                result.unreadable += 1;
                continue;
            };
            let path = entry.path();
            let kind = match entry.file_type() {
                Ok(kind) => kind,
                Err(_) => {
                    result.unreadable += 1;
                    continue;
                }
            };
            let followed = if kind.is_symlink() {
                std::fs::metadata(&path).ok()
            } else {
                None
            };
            if kind.is_dir() || followed.as_ref().is_some_and(|m| m.is_dir()) {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with('.') && name != "node_modules" && name != "target" {
                    directories.push(path);
                }
            } else if (kind.is_file() || followed.as_ref().is_some_and(|m| m.is_file()))
                && supported(&path)
            {
                result.files.push(path);
            }
        }
    }
    result.files.sort();
    result.files.dedup();
    result
}

fn match_files(files: &[PathBuf], query: &str) -> Result<Vec<usize>, String> {
    let mut child = Command::new("fzf")
        .env_remove("FZF_DEFAULT_OPTS")
        .env_remove("FZF_DEFAULT_OPTS_FILE")
        .env_remove("FZF_DEFAULT_COMMAND")
        .args([
            "--read0",
            "--print0",
            "--no-multi",
            &format!("--filter={query}"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start fzf: {e}"))?;
    let mut input = child.stdin.take().expect("fzf stdin is piped");
    let bytes: Vec<u8> = files
        .iter()
        .flat_map(|path| {
            path.as_os_str()
                .as_bytes()
                .iter()
                .copied()
                .chain(std::iter::once(0))
        })
        .collect();
    // Drain output while feeding input: large match sets must not deadlock on
    // the stdout pipe filling before the input writer has finished.
    let writer = std::thread::spawn(move || input.write_all(&bytes));
    let output = child.wait_with_output().map_err(|e| e.to_string());
    let _ = writer.join();
    let output = output?;
    match output.status.code() {
        Some(0) => {}
        Some(1) => return Ok(Vec::new()),
        _ => {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if message.is_empty() {
                format!("fzf exited with {}", output.status)
            } else {
                message
            });
        }
    }
    let lookup: HashMap<_, _> = files
        .iter()
        .enumerate()
        .map(|(i, path)| (path.clone(), i))
        .collect();
    output
        .stdout
        .split(|b| *b == 0)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let path = PathBuf::from(std::ffi::OsString::from_vec(record.to_vec()));
            lookup
                .get(&path)
                .copied()
                .ok_or_else(|| "fzf returned an unknown file.".to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::tests::Fixture;
    use ratatui::{backend::TestBackend, Terminal};

    fn ready(picker: &mut FilePicker) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while picker.scan.is_some() || picker.applied_query.as_ref() != Some(&picker.query) {
            picker.poll();
            assert!(
                std::time::Instant::now() < deadline,
                "picker failed to become ready"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn candidates_are_filtered_and_symlinked_download_directories_are_followed_without_cycles() {
        let fixture = Fixture::new();
        let file = fixture.appimage("App's spaces; $stuff.AppImage");
        std::fs::write(fixture.0.join("source.tar.gz"), "source").unwrap();
        for directory in [".cache", "node_modules", "target"] {
            std::fs::create_dir(fixture.0.join(directory)).unwrap();
            std::fs::write(fixture.0.join(directory).join("hidden.AppImage"), "hidden").unwrap();
        }
        let external = Fixture::new();
        let other = external.appimage("linked.AppImage");
        std::os::unix::fs::symlink(&external.0, fixture.0.join("Downloads")).unwrap();
        std::os::unix::fs::symlink(&fixture.0, external.0.join("cycle")).unwrap();
        let mut picker = FilePicker::for_user(&fixture.0, &fixture.0).unwrap();
        ready(&mut picker);
        assert_eq!(picker.files.len(), 2);
        assert!(picker.files.contains(&file.path));
        assert!(picker
            .files
            .iter()
            .any(|p| p.file_name() == other.path.file_name()));
    }

    #[test]
    fn empty_picker_remains_visible_and_enter_does_not_close_it() {
        let fixture = Fixture::new();
        let mut picker = FilePicker::for_user(&fixture.0, &fixture.0).unwrap();
        ready(&mut picker);
        assert!(picker.handle_key(KeyEvent::from(KeyCode::Enter)).is_none());
        let mut terminal = Terminal::new(TestBackend::new(120, 32)).unwrap();
        terminal
            .draw(|f| {
                f.render_widget(Paragraph::new("BACKGROUND"), f.area());
                picker.draw(f);
            })
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("No supported files found"));
        assert!(text.contains("fzf picker"));
        assert!(
            text.contains("BACKGROUND"),
            "picker must leave the dashboard visible"
        );
        assert_eq!(picker.handle_key(KeyEvent::from(KeyCode::Esc)), Some(None));
    }

    #[test]
    fn query_changes_use_real_fzf_and_never_select_stale_results() {
        if !crate::sys::has_bin("fzf") {
            return;
        }
        let fixture = Fixture::new();
        fixture.appimage("alpha.AppImage");
        let wanted = fixture.appimage("bravo's $file.AppImage");
        let mut picker = FilePicker::for_user(&fixture.0, &fixture.0).unwrap();
        ready(&mut picker);
        picker.handle_key(KeyEvent::from(KeyCode::Char('b')));
        assert!(picker.handle_key(KeyEvent::from(KeyCode::Enter)).is_none());
        picker.poll();
        picker.handle_key(KeyEvent::from(KeyCode::Char('r')));
        ready(&mut picker);
        assert_eq!(picker.matches.len(), 1);
        assert_eq!(
            picker.handle_key(KeyEvent::from(KeyCode::Enter)),
            Some(Some(wanted.path))
        );
    }

    #[test]
    fn cancellation_stops_discovery_and_small_windows_render_without_panicking() {
        let fixture = Fixture::new();
        let mut picker = FilePicker::for_user(&fixture.0, &fixture.0).unwrap();
        let cancel = picker.cancel.clone();
        for (width, height) in [(1, 1), (20, 5)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|f| picker.draw(f)).unwrap();
        }
        drop(picker);
        assert!(cancel.load(Ordering::Relaxed));
    }
}
