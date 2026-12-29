#!/usr/bin/env bash
#
# install.sh — Install OpenDeck from the latest GitHub release.
#
# Installs, by default:
#   1. the `open-deck-server` binary into ~/.local/bin
#
# With --android, also downloads the debug APK for sideloading.
# With --desktop-web, downloads the Tauri desktop console bundle.
#
# Usage:
#   ./scripts/install.sh [--server-only | --android | --desktop-web]
set -euo pipefail

REPO="hieudoanm/open.deck"
BASE_URL="https://github.com/${REPO}/releases/latest/download"

MODE="all"
case "${1:-}" in
    --server-only)  MODE="server" ;;
    --android)      MODE="android" ;;
    --desktop-web)  MODE="desktop-web" ;;
    "" ) ;;
    *) echo "usage: $0 [--server-only | --android | --desktop-web]" >&2; exit 2 ;;
esac

want_server()     { [ "$MODE" = "all" ] || [ "$MODE" = "server" ]; }
want_android()    { [ "$MODE" = "all" ] || [ "$MODE" = "android" ]; }
want_desktop_web(){ [ "$MODE" = "all" ] || [ "$MODE" = "desktop-web" ]; }

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

# ---------- server ----------
install_server() {
    local os arch asset
    os="$(uname -s | tr '[:upper:]' '[:lower:]')"
    arch="$(uname -m)"
    case "$arch" in
        arm64|aarch64) arch="aarch64" ;;
        x86_64|amd64)  arch="x86_64" ;;
    esac
    case "$os/$arch" in
        darwin/aarch64) asset="server-open-deck-aarch64-apple-darwin" ;;
        darwin/x86_64)  asset="server-open-deck-x86_64-apple-darwin" ;;
        linux/x86_64)   asset="server-open-deck-x86_64-unknown-linux-gnu" ;;
        linux/aarch64)  asset="server-open-deck-aarch64-unknown-linux-gnu" ;;
        mingw*|msys*|cygwin*|windows*)
            case "$arch" in
                aarch64) asset="server-open-deck-aarch64-pc-windows-msvc.exe" ;;
                *)       asset="server-open-deck-x86_64-pc-windows-msvc.exe" ;;
            esac
            echo "Windows: download ${asset} manually" >&2
            echo "  ${BASE_URL}/${asset}" >&2
            return 1 ;;
        *)
            echo "unsupported platform: $os/$arch" >&2
            return 1 ;;
    esac

    echo "Downloading ${asset}..."
    if ! curl -fsSL "${BASE_URL}/${asset}" -o "$TMP_DIR/open-deck-server"; then
        echo "error: could not download ${BASE_URL}/${asset}" >&2
        echo "hint: no prebuilt release yet — build locally: cargo build --release -p open-deck-server (from repo root)" >&2
        return 1
    fi

    local bin_dir="$HOME/.local/bin"
    mkdir -p "$bin_dir"
    install -m 0755 "$TMP_DIR/open-deck-server" "$bin_dir/open-deck-server"
    echo "open-deck-server installed to ${bin_dir}/open-deck-server"

    case ":$PATH:" in
        *":$bin_dir:"*) ;;
        *) echo "note: ${bin_dir} is not on your PATH — add: export PATH=\"${bin_dir}:\$PATH\"" ;;
    esac
}

# ---------- android ----------
install_android() {
    echo "Downloading mobile-android-open-deck.apk..."
    local dest="$HOME/Downloads/mobile-android-open-deck.apk"
    mkdir -p "$HOME/Downloads"
    if ! curl -fsSL "${BASE_URL}/mobile-android-open-deck.apk" -o "$dest"; then
        echo "error: could not download ${BASE_URL}/mobile-android-open-deck.apk" >&2
        echo "hint: build locally: cd packages/apps/native/mobile/android && ./gradlew assembleDebug" >&2
        return 1
    fi
    echo "APK saved to ${dest}"
    echo "Sideload it onto your phone (adb install ${dest}, or copy + tap to install)."
}

# ---------- desktop web (Tauri) ----------
install_desktop_web() {
    local os arch asset dest
    os="$(uname -s | tr '[:upper:]' '[:lower:]')"
    arch="$(uname -m)"
    case "$arch" in
        arm64|aarch64) arch="aarch64" ;;
        x86_64|amd64)  arch="x86_64" ;;
    esac
    case "$os/$arch" in
        darwin/arm64|darwin/aarch64) asset="desktop-web-macos-arm64-open-deck.dmg" ;;
        darwin/x86_64)               asset="desktop-web-macos-x64-open-deck.dmg" ;;
        linux/x86_64)                asset="desktop-web-linux-x64-open-deck.AppImage" ;;
        linux/aarch64)               asset="desktop-web-linux-x64-open-deck.AppImage" ;;
        mingw*|msys*|cygwin*|windows*)
            echo "Windows: download desktop-web-windows-x64-open-deck-setup.exe manually" >&2
            echo "  ${BASE_URL}/desktop-web-windows-x64-open-deck-setup.exe" >&2
            return 1 ;;
        *)
            echo "unsupported platform: $os/$arch" >&2
            return 1 ;;
    esac

    dest="$HOME/Downloads/$asset"
    echo "Downloading ${asset}..."
    if ! curl -fsSL "${BASE_URL}/${asset}" -o "$dest"; then
        echo "error: could not download ${BASE_URL}/${asset}" >&2
        echo "hint: build locally: cd packages/apps/cross/tauri/desktop && pnpm tauri:build" >&2
        return 1
    fi
    echo "Saved to ${dest}"
    case "$asset" in
        *.AppImage) echo "Run it: chmod +x ${dest} && ${dest}" ;;
        *.dmg)      echo "Open the dmg and drag OpenDeck Desktop to Applications." ;;
    esac
}

rc=0
want_server      && install_server       || true
want_android     && install_android      || true
want_desktop_web && install_desktop_web  || true
exit $rc
