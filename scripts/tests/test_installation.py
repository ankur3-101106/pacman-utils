"""Installer regression checks using temporary destinations and mocked commands.

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import os
from pathlib import Path
import pty
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


class InstallationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="archman-install-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.destination = self.root / "installed"
        self.destination.mkdir()
        self.target = self.destination / "archman"
        self.repo = self.root / "repo"
        self.repo.mkdir()
        (self.repo / "Cargo.toml").write_text('name = "archman"\n')
        self.installer = self.repo / "install.sh"
        self.installer.write_text(
            (ROOT / "install.sh").read_text().replace(
                'INSTALL_BIN="/usr/local/bin/archman"',
                f'INSTALL_BIN="{self.target}"',
            )
        )
        self.log = self.root / "commands.log"
        self.env = dict(os.environ, PATH=f"{self.bin}:/usr/bin:/bin", MOCK_LOG=str(self.log))
        self.mock("sudo", 'exec "$@"\n')
        self.mock("cargo", '''
printf '%s\\n' "$*" >> "$MOCK_LOG"
if [[ ${MOCK_BUILD_FAIL:-0} == 1 ]]; then exit 17; fi
while (( $# )); do
    if [[ $1 == --target-dir ]]; then output=$2; break; fi
    shift
done
mkdir -p "$output/release"
printf '#!/bin/sh\\necho new-version\\n' > "$output/release/archman"
chmod 755 "$output/release/archman"
''')

    def mock(self, name, body):
        path = self.bin / name
        path.write_text("#!/bin/bash\nset -eu\n" + body)
        path.chmod(0o755)

    def run_installer(self, *args, reply=None):
        command = ["/bin/bash", str(self.installer), *args]
        if reply is None:
            return subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True,
                                  env=self.env, cwd=self.repo, start_new_session=True, timeout=10)
        master, slave = pty.openpty()
        try:
            process = subprocess.Popen(command, stdin=slave, stdout=subprocess.PIPE,
                                       stderr=subprocess.PIPE, env=self.env, cwd=self.repo,
                                       start_new_session=True)
            os.write(master, reply.encode())
            stdout, stderr = process.communicate(timeout=10)
            return subprocess.CompletedProcess(command, process.returncode, stdout, stderr)
        finally:
            os.close(master)
            os.close(slave)

    def test_no_terminal_skips_installation(self):
        result = self.run_installer()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.target.exists())
        self.assertIn(b"Skipped installation", result.stdout)

    def test_yes_installs_locked_build_from_custom_target_directory(self):
        self.env["CARGO_TARGET_DIR"] = "custom target directory"
        result = self.run_installer("--yes")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("new-version", self.target.read_text())
        self.assertEqual(self.target.stat().st_mode & 0o777, 0o755)
        self.assertIn("--locked", self.log.read_text())
        self.assertTrue((self.repo / "custom target directory/release/archman").exists())

    def test_interactive_default_and_decline_remain_supported(self):
        for reply, installed in (("n\n", False), ("\n", True)):
            with self.subTest(reply=reply):
                result = self.run_installer(reply=reply)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(self.target.exists(), installed)

    def test_failed_build_preserves_existing_installation(self):
        self.target.write_text("old-version")
        self.env["MOCK_BUILD_FAIL"] = "1"
        result = self.run_installer("--yes")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.target.read_text(), "old-version")

    def test_failed_copy_preserves_existing_installation_and_cleans_stage(self):
        self.target.write_text("old-version")
        self.mock("install", 'printf partial > "${@: -1}"\nexit 23\n')
        result = self.run_installer("--yes")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.target.read_text(), "old-version")
        self.assertEqual(list(self.destination.iterdir()), [self.target])

    def test_piped_installer_clones_builds_and_cleans_workspace(self):
        self.mock("git", '''
destination=${@: -2:1}
printf 'name = "archman"\\n' > "$destination/Cargo.toml"
''')
        work = self.root / "work"
        work.mkdir()
        scratch = self.root / "scratch"
        scratch.mkdir()
        self.env["TMPDIR"] = str(scratch)
        for args in ((), ("--yes",)):
            with self.subTest(args=args):
                result = subprocess.run(["/bin/bash", "-s", "--", *args],
                                        input=self.installer.read_bytes(), capture_output=True,
                                        env=self.env, cwd=work, start_new_session=True, timeout=10)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(self.target.exists(), bool(args))
                self.assertTrue((work / "archman").exists())
                self.assertEqual(list(scratch.iterdir()), [])

    def brew_script(self, function):
        source = (ROOT / "src/screens/registry.rs").read_text()
        body = source.split(f"pub fn {function}(", 1)[1]
        script = re.search(r'let script = r#"(.*?)"#;', body, re.S).group(1)
        self.user_dir = self.root / "user"
        self.user_dir.mkdir(exist_ok=True)
        # Redirect every built-in installation path before executing the script.
        return script.replace("$HOME", str(self.user_dir)).replace(
            "/home/linuxbrew", str(self.root / "linuxbrew")
        ).replace("/usr/local/bin/brew", str(self.destination / "brew"))

    def run_brew(self, script, *args):
        return subprocess.run(["/bin/bash", "-c", script, "archman", *args],
                              capture_output=True, env=self.env, timeout=10)

    def test_homebrew_download_failure_stops_install_and_uninstall(self):
        self.mock("curl", "exit 22\n")
        self.mock("pacman", 'printf "%s\\n" "$*" >> "$MOCK_LOG"\n')
        for function in ("install_brew", "uninstall_brew"):
            with self.subTest(function=function):
                result = self.run_brew(self.brew_script(function))
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn(b"finished successfully", result.stdout)
                self.assertNotIn(b"uninstalled successfully", result.stdout)

    def test_homebrew_uninstaller_failure_preserves_configuration(self):
        script = self.brew_script("uninstall_brew")
        rc = self.user_dir / ".bashrc"
        rc.write_text("# Homebrew user configuration\necho keep-me\n")
        self.mock("curl", "printf 'exit 7\\n'\n")
        result = self.run_brew(script)
        self.assertEqual(result.returncode, 7)
        self.assertIn("keep-me", rc.read_text())

    def test_homebrew_cleanup_preserves_user_files_and_unrelated_symlink(self):
        script = self.brew_script("uninstall_brew")
        rc = self.user_dir / ".bashrc"
        user_config = '# Homebrew user settings\neval "$(custom-brew shellenv)"\n'
        rc.write_text(user_config + "# >>> archman Homebrew >>>\nowned\n"
                      "# <<< archman Homebrew <<<\n")
        prefix = self.user_dir / ".linuxbrew"
        prefix.mkdir()
        (prefix / "user-file").write_text("keep")
        link = self.destination / "brew"
        link.symlink_to(self.root / "unrelated-brew")
        self.mock("curl", "printf 'exit 0\\n'\n")
        result = self.run_brew(script)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(rc.read_text(), user_config)
        self.assertTrue((prefix / "user-file").exists())
        self.assertTrue(link.is_symlink())

    def test_homebrew_cancelled_uninstall_preserves_configuration(self):
        script = self.brew_script("uninstall_brew")
        brew = self.user_dir / ".linuxbrew/bin/brew"
        brew.parent.mkdir(parents=True)
        brew.write_text("#!/bin/sh\nexit 0\n")
        brew.chmod(0o755)
        rc = self.user_dir / ".bashrc"
        original = "# >>> archman Homebrew >>>\nowned\n# <<< archman Homebrew <<<\n"
        rc.write_text(original)
        self.mock("curl", "printf 'exit 0\\n'\n")
        result = self.run_brew(script)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(rc.read_text(), original)

    def test_homebrew_cleanup_removes_matching_symlink(self):
        script = self.brew_script("uninstall_brew")
        link = self.destination / "brew"
        link.symlink_to(self.user_dir / ".linuxbrew/bin/brew")
        self.mock("curl", "printf 'exit 0\\n'\n")
        result = self.run_brew(script)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(link.is_symlink())

    def test_homebrew_uninstaller_force_depends_on_native_confirmation(self):
        script = self.brew_script("uninstall_brew")
        self.mock("curl", '''cat <<'SCRIPT'
printf '%s|%s' "${NONINTERACTIVE:-}" "$*" > "$MOCK_LOG"
SCRIPT
''')
        for args, expected in (((), "|"), (("--noconfirm",), "1|--force")):
            result = self.run_brew(script, *args)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(self.log.read_text(), expected)

    def test_homebrew_dependency_confirmation_is_forwarded(self):
        script = self.brew_script("install_brew")
        self.mock("pacman", 'printf "%s\\n" "$*" > "$MOCK_LOG"\nexit 17\n')
        for args in ((), ("--noconfirm",)):
            result = self.run_brew(script, *args)
            self.assertEqual(result.returncode, 17)
            self.assertEqual("--noconfirm" in self.log.read_text(), bool(args))

    def test_homebrew_install_writes_working_shell_integration(self):
        script = self.brew_script("install_brew")
        rc = self.user_dir / ".bashrc"
        rc.write_text("# existing settings\n")
        brew = self.user_dir / ".linuxbrew/bin/brew"
        brew.parent.mkdir(parents=True)
        brew.write_text("#!/bin/bash\nif [[ $1 == shellenv ]]; then "
                        "echo 'export ARCHMAN_BREW_TEST=1'; else echo test-version; fi\n")
        brew.chmod(0o755)
        self.mock("curl", "printf 'exit 0\\n'\n")
        self.mock("pacman", "exit 0\n")
        for _ in range(2):
            result = self.run_brew(script)
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(rc.read_text().count("# >>> archman Homebrew >>>"), 1)
        result = subprocess.run(["bash", "-c", 'source "$1"; echo "$ARCHMAN_BREW_TEST"',
                                 "test", str(rc)], capture_output=True, env=self.env)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), b"1")

    def test_embedded_scripts_have_valid_bash_syntax(self):
        for filename in ("registry.rs", "mirrors.rs"):
            source = (ROOT / "src/screens" / filename).read_text()
            for script in re.findall(r'let script = r#"(.*?)"#;', source, re.S):
                result = subprocess.run(["bash", "-n"], input=script.encode(), capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
