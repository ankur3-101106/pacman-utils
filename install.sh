#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────
# install.sh — Build archman, then optionally install it system-wide
#
# archman is a native Rust application (ratatui interface).
# Supports both local repository builds (./install.sh) and direct
# one-liner installation via curl (curl -fsSL .../install.sh | bash).
# ──────────────────────────────────────────────────────────────────────

set -euo pipefail

INSTALL_BIN="/usr/local/bin/archman"
REPO_URL="https://github.com/ankur3-101106/pacman-utils.git"
IS_TEMP_CLONE=0
AUTO_YES=0

for arg in "${@:-}"; do
    case "$arg" in
        -y|--yes) AUTO_YES=1 ;;
    esac
done

echo ""
echo "  ╔═════════════════════════════════════════╗"
echo "  ║      archman — Build & Install          ║"
echo "  ╚═════════════════════════════════════════╝"
echo ""

# Locate cargo (rustup installs to ~/.cargo/bin which may not be on PATH, or SUDO_USER's home)
CARGO=""
if command -v cargo &>/dev/null; then
    CARGO=cargo
elif [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    CARGO="$HOME/.cargo/bin/cargo"
elif [[ -n "${SUDO_USER:-}" ]] && command -v getent &>/dev/null; then
    sudo_home="$(getent passwd "$SUDO_USER" | cut -d: -f6)" || sudo_home=""
    if [[ -n "$sudo_home" && -x "$sudo_home/.cargo/bin/cargo" ]]; then
        CARGO="$sudo_home/.cargo/bin/cargo"
    fi
fi
if [[ -z "$CARGO" && -x "/usr/bin/cargo" ]]; then
    CARGO="/usr/bin/cargo"
fi

if [[ -z "$CARGO" ]]; then
    echo "  ERROR: cargo not found."
    echo "  Install the Rust toolchain first:"
    echo "    sudo pacman -S rust"
    echo "  or via rustup:"
    echo "    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
fi

# Determine source directory (local clone vs piped from curl)
if [[ -n "${BASH_SOURCE[0]:-}" && -f "$(dirname "${BASH_SOURCE[0]}")/Cargo.toml" ]]; then
    SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
elif [[ -f "./Cargo.toml" ]] && grep -q 'name = "archman"' "./Cargo.toml" 2>/dev/null; then
    SRC_DIR="$(pwd)"
else
    echo "  Fetching source repository from GitHub..."
    if ! command -v git &>/dev/null; then
        echo "  ERROR: git not found. Please install git:"
        echo "    sudo pacman -S git"
        exit 1
    fi
    SRC_DIR="$(mktemp -d "${TMPDIR:-/tmp}/archman-build.XXXXXX")"
    IS_TEMP_CLONE=1
    trap 'if [[ "$IS_TEMP_CLONE" -eq 1 && -d "$SRC_DIR" ]]; then rm -rf "$SRC_DIR"; fi' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    git clone --depth=1 "$REPO_URL" "$SRC_DIR" --quiet
fi

echo "  Building archman (release mode)..."
# Specify the output directory explicitly so Cargo configuration cannot make
# us pick up an old binary from a different build directory.
BUILD_DIR="${CARGO_TARGET_DIR:-$SRC_DIR/target}"
if [[ "$BUILD_DIR" != /* ]]; then
    BUILD_DIR="$SRC_DIR/$BUILD_DIR"
fi
(cd "$SRC_DIR" && "$CARGO" build --release --locked --target-dir "$BUILD_DIR")

BIN="$BUILD_DIR/release/archman"
if [[ ! -x "$BIN" ]]; then
    echo "  ERROR: build finished but no binary was produced at:"
    echo "    $BIN"
    exit 1
fi

SIZE="$(du -h "$BIN" | cut -f1)"
echo ""
echo "  ✔ Build complete: $BIN ($SIZE)"
echo ""

# Handle user input even when script is piped via curl ... | bash
reply="n"
if [[ "$AUTO_YES" -eq 1 ]]; then
    reply="y"
elif [[ -t 0 ]]; then
    read -rp "  Install to $INSTALL_BIN? [Y/n] " reply || reply="n"
elif [[ -c /dev/tty ]]; then
    { read -rp "  Install to $INSTALL_BIN? [Y/n] " reply </dev/tty; } || reply="n"
fi

if [[ "$reply" =~ ^[Nn] ]]; then
    if [[ "$IS_TEMP_CLONE" -eq 1 ]]; then
        cp "$BIN" "./archman"
        chmod 755 "./archman"
        echo ""
        echo "  Skipped system install. Binary saved to current directory:"
        echo "    ./archman"
        echo ""
    else
        echo ""
        echo "  Skipped installation. Run the binary directly:"
        echo "    $BIN"
        echo ""
    fi
    exit 0
fi

echo ""
echo "  Installing to $INSTALL_BIN..."
# Stage beside the destination so replacement is atomic, including when the
# old executable is running. A failed copy leaves the installed binary intact.
INSTALL_SCRIPT='set -eu
stage=$(mktemp "${2}.XXXXXX")
trap '\''rm -f -- "$stage"'\'' EXIT
trap '\''exit 1'\'' HUP INT TERM
install -m 755 -- "$1" "$stage"
mv -fT -- "$stage" "$2"
'
if [[ $EUID -eq 0 ]]; then
    bash -c "$INSTALL_SCRIPT" archman-install "$BIN" "$INSTALL_BIN"
else
    sudo bash -c "$INSTALL_SCRIPT" archman-install "$BIN" "$INSTALL_BIN"
fi

echo ""
echo "  ✔ archman installed successfully!"
echo ""
echo "  Run 'archman' to start."
echo ""
