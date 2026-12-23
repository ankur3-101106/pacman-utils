//! Local application files: AppImages and native pacman packages only.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::cmd::CommandSpec;
use crate::settings::Settings;
use crate::tx::{OperationKind, PackageManager, TransactionSpec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    AppImage,
    ArchPackage,
}

#[derive(Clone, Debug)]
pub struct LocalFile {
    pub path: PathBuf,
    pub kind: FileKind,
    pub size: u64,
}

pub(crate) const ARCH_PACKAGE_SUFFIXES: &[&str] = &[
    ".pkg.tar",
    ".pkg.tar.zst",
    ".pkg.tar.xz",
    ".pkg.tar.gz",
    ".pkg.tar.bz2",
    ".pkg.tar.lz4",
    ".pkg.tar.lzo",
];

/// Inspect file metadata and the AppImage header without running the file.
/// Native package metadata is subsequently validated by pacman's print mode.
pub fn inspect_file(path: &Path) -> Result<LocalFile, String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("Cannot open file: {e}"))?;
    let path_text = path.to_str().ok_or("The file path must be valid UTF-8.")?;
    if path_text.chars().any(char::is_control) {
        return Err("The file path must not contain control characters.".into());
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Missing filename.")?;
    let lower = name.to_ascii_lowercase();
    let kind = if lower.ends_with(".appimage") {
        FileKind::AppImage
    } else if ARCH_PACKAGE_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
    {
        FileKind::ArchPackage
    } else {
        return Err("Unsupported file. Choose an .AppImage or native Arch .pkg.tar.* package; generic archives and source builds are not supported.".into());
    };

    // Opening with O_NONBLOCK avoids blocking on a FIFO disguised as a package.
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(&path)
        .map_err(|e| format!("Cannot read file: {e}"))?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err("Choose a non-empty regular file.".into());
    }
    if kind == FileKind::AppImage {
        let mut header = [0; 16];
        file.read_exact(&mut header)
            .map_err(|_| "AppImage header is incomplete.")?;
        if &header[..4] != b"\x7fELF" || &header[8..10] != b"AI" || !matches!(header[10], 1 | 2) {
            return Err(
                "This file does not have a supported AppImage header (type 1 or 2).".into(),
            );
        }
    }
    Ok(LocalFile {
        path,
        kind,
        size: metadata.len(),
    })
}

pub fn expand_path(input: &str, home: &Path) -> PathBuf {
    input
        .trim()
        .strip_prefix("~/")
        .map(|rest| home.join(rest))
        .unwrap_or_else(|| PathBuf::from(input.trim()))
}

// Paths and launcher contents are positional arguments, never shell source.
// Stage both files before replacing the AppImage; never execute the input file.
const INSTALL_APPIMAGE: &str = r#"set -eu
source=$1
destination=$2
launcher=$3
stage=
desktop_stage=
trap 'rm -f -- "$stage" "$desktop_stage"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -p -- "$(dirname -- "$destination")"
stage=$(mktemp "${destination}.XXXXXX")
install -m 755 -- "$source" "$stage"
if [ -n "$launcher" ]; then
    mkdir -p -- "$(dirname -- "$launcher")"
    desktop_stage=$(mktemp "${launcher}.XXXXXX")
    printf '%s' "$4" > "$desktop_stage"
    chmod 644 -- "$desktop_stage"
fi
mv -fT -- "$stage" "$destination"
if [ -n "$launcher" ]; then
    mv -fT -- "$desktop_stage" "$launcher"
fi
printf 'Installed AppImage: %s\n' "$destination"
"#;

/// Desktop-entry values are decoded once before Exec argument quoting.
fn desktop_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn desktop_exec(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '%' => quoted.push_str("%%"),
            '\\' | '"' | '`' | '$' => {
                quoted.push('\\');
                quoted.push(c);
            }
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    desktop_value(&quoted)
}

impl LocalFile {
    pub fn appimage_destination(&self, home: &Path) -> PathBuf {
        home.join(".local/share/archman/appimages")
            .join(self.path.file_name().unwrap())
    }

    pub fn transaction(
        &self,
        settings: &Settings,
        home: &Path,
        desktop: bool,
    ) -> Result<TransactionSpec, String> {
        if self.kind == FileKind::ArchPackage {
            return Ok(TransactionSpec::install_local_package(
                settings,
                self.path.to_str().unwrap(),
            ));
        }
        if !home.is_absolute() {
            return Err("An absolute home directory is required for AppImage installation.".into());
        }
        let filename = self.path.file_name().unwrap().to_str().unwrap();
        if filename.len() > 200 {
            return Err("Rename this AppImage to a filename of at most 200 bytes.".into());
        }
        let destination = self.appimage_destination(home);
        if destination == self.path || destination.canonicalize().ok().as_ref() == Some(&self.path)
        {
            return Err("This AppImage is already in its installation location.".into());
        }
        let destination_text = destination
            .to_str()
            .ok_or("The destination path must be valid UTF-8.")?;
        if destination_text.chars().any(char::is_control)
            || (desktop && destination_text.contains('='))
        {
            return Err("The destination path cannot be represented in a desktop launcher. Disable the launcher or use a different home directory.".into());
        }
        let launcher = if desktop {
            home.join(".local/share/applications")
                .join(format!("archman-{filename}.desktop"))
        } else {
            PathBuf::new()
        };
        let launcher_text = launcher
            .to_str()
            .ok_or("The launcher path must be valid UTF-8.")?;
        let name = self.path.file_stem().unwrap().to_str().unwrap();
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={}\nIcon=application-x-executable\nTerminal=false\nCategories=Utility;\n",
            desktop_value(name), desktop_exec(destination_text),
        );
        let command = CommandSpec::interactive(
            "install-appimage",
            "sh",
            &[
                "-c",
                INSTALL_APPIMAGE,
                "archman-appimage",
                self.path.to_str().unwrap(),
                destination_text,
                launcher_text,
                &entry,
            ],
        )
        .note(format!("Install AppImage to {destination_text}"))
        .result(
            format!("AppImage installed: {destination_text}"),
            "AppImage installation failed; check runner output.",
            "INSTALL: AppImage install finished",
        );
        let replacement = if destination.exists() {
            "Replaces the existing AppImage at this destination. "
        } else {
            ""
        };
        Ok(TransactionSpec {
            operation: OperationKind::InstallFile,
            manager: PackageManager::AppImage,
            command,
            targets: vec![self.path.to_str().unwrap().to_string()],
            requires_root: false,
            requires_network: false,
            preview_cmd: None,
            preview_note: Some(format!(
                "{replacement}Copy {} to {destination_text}, set executable permissions. Desktop launcher: {}. The AppImage is not executed or registered with pacman.",
                crate::tx::format_bytes(self.size), if desktop { launcher_text } else { "disabled" },
            )),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    pub(crate) struct Fixture(pub PathBuf);

    impl Fixture {
        pub fn new() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir =
                std::env::temp_dir().join(format!("archman-local-{}-{nonce}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        pub fn appimage(&self, name: &str) -> LocalFile {
            let path = self.0.join(name);
            let mut header = vec![0; 64];
            header[..4].copy_from_slice(b"\x7fELF");
            header[8..11].copy_from_slice(b"AI\x02");
            fs::write(&path, header).unwrap();
            inspect_file(&path).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_appimages_and_arch_package_formats_are_accepted() {
        let fixture = Fixture::new();
        for name in [
            "app.tar.gz",
            "app.tar.xz",
            "app.zip",
            "app.deb",
            "app.rpm",
            "app.pkg.tar.zst.sig",
        ] {
            let path = fixture.0.join(name);
            fs::write(&path, "not a supported application").unwrap();
            assert!(inspect_file(&path)
                .unwrap_err()
                .contains("Unsupported file"));
        }
        for name in [
            "app.pkg.tar.zst",
            "app.pkg.tar.xz",
            "app.pkg.tar.gz",
            "app.pkg.tar",
        ] {
            let path = fixture.0.join(name);
            fs::write(&path, "metadata will be validated by pacman").unwrap();
            assert_eq!(inspect_file(&path).unwrap().kind, FileKind::ArchPackage);
        }
        assert_eq!(fixture.appimage("App.AppImage").kind, FileKind::AppImage);
    }

    #[test]
    fn invalid_headers_empty_files_directories_and_missing_files_are_rejected() {
        let fixture = Fixture::new();
        let path = fixture.0.join("fake.AppImage");
        fs::write(&path, b"#!/bin/sh\necho must-not-run\n").unwrap();
        assert!(inspect_file(&path).is_err());
        fs::write(&path, []).unwrap();
        assert!(inspect_file(&path).is_err());
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(inspect_file(&path).is_err());
        assert!(inspect_file(&fixture.0.join("missing.AppImage")).is_err());
    }

    #[test]
    fn type_one_header_is_supported_and_unknown_type_is_rejected() {
        let fixture = Fixture::new();
        let file = fixture.appimage("legacy.AppImage");
        let mut bytes = fs::read(&file.path).unwrap();
        bytes[10] = 1;
        fs::write(&file.path, &bytes).unwrap();
        assert!(inspect_file(&file.path).is_ok());
        bytes[10] = 99;
        fs::write(&file.path, &bytes).unwrap();
        assert!(inspect_file(&file.path).is_err());
    }

    #[test]
    fn native_package_paths_are_single_arguments_and_confirm_flags_precede_delimiter() {
        let fixture = Fixture::new();
        let path = fixture
            .0
            .join("app's $(touch injected) package.pkg.tar.zst");
        fs::write(&path, "package").unwrap();
        let file = inspect_file(&path).unwrap();
        for native_confirm in [true, false] {
            let mut settings = Settings::default();
            settings.set("NATIVE_CONFIRM", native_confirm.to_string());
            let tx = file.transaction(&settings, &fixture.0, true).unwrap();
            let mut expected = vec!["pacman", "-U"];
            if !native_confirm {
                expected.push("--noconfirm");
            }
            expected.extend(["--", path.to_str().unwrap()]);
            assert_eq!(tx.command.program, "sudo");
            assert_eq!(tx.command.args, expected);
            let preview = tx.preview_cmd.unwrap();
            assert_eq!(
                preview.args,
                vec!["-U", "--print", "--", path.to_str().unwrap()]
            );
            assert!(!fixture.0.join("injected").exists());
        }
    }

    #[test]
    fn appimage_install_copies_atomically_and_creates_optional_launcher_without_execution() {
        let fixture = Fixture::new();
        let file = fixture.appimage("App's $name; %f.AppImage");
        let home = fixture.0.join("home with $dollar and spaces");
        let tx = file.transaction(&Settings::default(), &home, true).unwrap();
        let destination = file.appimage_destination(&home);
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        fs::write(&destination, "old image").unwrap();
        let old_inode = fixture.0.join("old-image");
        fs::hard_link(&destination, &old_inode).unwrap();
        let result = crate::cmd::CommandEngine::new()
            .run_capture(&tx.command)
            .unwrap();
        assert!(result.is_success(), "{}", result.stderr_trimmed());
        assert_eq!(
            fs::read(&destination).unwrap(),
            fs::read(&file.path).unwrap()
        );
        assert_eq!(fs::read_to_string(&old_inode).unwrap(), "old image");
        assert_eq!(
            fs::metadata(&destination).unwrap().permissions().mode() & 0o7777,
            0o755
        );
        let launcher = home
            .join(".local/share/applications")
            .join("archman-App's $name; %f.AppImage.desktop");
        let entry = fs::read_to_string(launcher).unwrap();
        assert!(entry.contains("%%f.AppImage\""));
        assert!(entry.contains("\\\\$name"));
        assert!(entry.contains("Terminal=false"));
        assert_eq!(
            fs::read_dir(destination.parent().unwrap()).unwrap().count(),
            1
        );

        let no_launcher_home = fixture.0.join("without-launcher");
        let tx = file
            .transaction(&Settings::default(), &no_launcher_home, false)
            .unwrap();
        assert!(crate::cmd::CommandEngine::new()
            .run_capture(&tx.command)
            .unwrap()
            .is_success());
        assert!(!no_launcher_home.join(".local/share/applications").exists());
    }

    #[test]
    fn failed_appimage_copy_leaves_existing_installation_and_cleans_stage() {
        let fixture = Fixture::new();
        let file = fixture.appimage("App.AppImage");
        let home = fixture.0.join("home");
        let tx = file
            .transaction(&Settings::default(), &home, false)
            .unwrap();
        let destination = file.appimage_destination(&home);
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        fs::write(&destination, "old image").unwrap();
        fs::remove_file(&file.path).unwrap();
        let result = crate::cmd::CommandEngine::new()
            .run_capture(&tx.command)
            .unwrap();
        assert!(!result.is_success());
        assert_eq!(fs::read_to_string(&destination).unwrap(), "old image");
        assert_eq!(
            fs::read_dir(destination.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[test]
    fn preflight_accepts_quoted_paths_and_ignores_pacman_lock_only_for_appimages() {
        let fixture = Fixture::new();
        let file = fixture.appimage("App's file.AppImage");
        let tx = file
            .transaction(&Settings::default(), &fixture.0.join("home"), false)
            .unwrap();
        let mut env = crate::tx::PreflightEnv::mock();
        env.lock_exists = true;
        env.active_pids = vec!["123".into()];
        assert!(!crate::tx::run_preflight(&tx, &env).is_blocked());
        fs::remove_file(&file.path).unwrap();
        assert!(crate::tx::run_preflight(&tx, &env).is_blocked());

        let package = fixture.0.join("App's file.pkg.tar.zst");
        fs::write(&package, "package").unwrap();
        let tx =
            TransactionSpec::install_local_package(&Settings::default(), package.to_str().unwrap());
        assert!(crate::tx::run_preflight(&tx, &env).is_blocked());
        env.lock_exists = false;
        assert!(!crate::tx::run_preflight(&tx, &env).is_blocked());
    }

    #[test]
    fn home_expansion_and_desktop_exec_escaping_are_literal() {
        assert_eq!(
            expand_path(" ~/Downloads/a.AppImage ", Path::new("/home/user")),
            Path::new("/home/user/Downloads/a.AppImage")
        );
        assert_eq!(
            expand_path("$HOME/a.AppImage", Path::new("/home/user")),
            Path::new("$HOME/a.AppImage")
        );
        assert_eq!(
            desktop_exec("/a b/quote\"$`\\%.AppImage"),
            "\"/a b/quote\\\\\"\\\\$\\\\`\\\\\\\\%%.AppImage\""
        );
    }
}
