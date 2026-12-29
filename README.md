# OpenDeck

[![CI](https://github.com/hieudoanm/open.deck/actions/workflows/ci.yaml/badge.svg?branch=master)](https://github.com/hieudoanm/open.deck/actions/workflows/ci.yaml?branch=master)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Topics: `rust`, `remote-desktop`, `android`, `ios`, `swift`, `kotlin`,
`websocket`

Turn an old phone into a "Steam Deck"-style remote desktop companion for your
PC. A companion server running on Windows, Linux, or macOS streams your desktop
to the phone, which sends touch/keyboard/mouse input back.

![OpenDeck — remote desktop companion](assets/branding/png/og.png)

**Live demo:** <https://hieudoanm.github.io/open.deck/>

## Table of Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Architecture](#architecture)
- [Repository layout](#repository-layout)
- [Quick start](#quick-start)
- [Protocol](#protocol)
- [Development](#development)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Low-latency streaming** — JPEG frames over a single WebSocket with
  configurable `--fps` and `--quality`.
- **Full input back-channel** — touch, mouse, keyboard and text messages
  injected into the host desktop (`xcap` capture + `enigo` input).
- **Pairing token auth** — server prints a token (or `OPENSDECK_TOKEN`); desktop
  companions render it as a scannable QR code.
- **Cross-platform** — Rust/Axum server for Windows, Linux and macOS; Android
  (Kotlin/Compose) and iOS (SwiftUI) clients; optional GTK4, SwiftUI and WinUI 3
  companion apps that manage the server lifecycle.
- **No cloud** — direct LAN WebSocket; nothing leaves your network.

## Screenshots

| Pairing                                                                                                                       | Live desktop stream                                                                                           |
| ----------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| ![Connect with pairing token](packages/apps/cross/tauri/mobile/screenshots/00-connect.png)                                    | ![Live desktop stream with input controls](packages/apps/cross/tauri/mobile/screenshots/01-stream.png)        |
| **Host controls**                                                                                                             | **System monitor**                                                                                            |
| ![Host hardware controls — Wi-Fi, sound, Bluetooth, brightness](packages/apps/cross/tauri/mobile/screenshots/02-controls.png) | ![System stats — CPU, memory, disk, network](packages/apps/cross/tauri/mobile/screenshots/03-system.png)      |
| **Widgets**                                                                                                                   | **Clock suite**                                                                                               |
| ![Info widgets — weather, crypto, forex, stocks](packages/apps/cross/tauri/mobile/screenshots/04-widgets.png)                 | ![Clock, pomodoro, countdown, timer, stopwatch](packages/apps/cross/tauri/mobile/screenshots/05-clock.png)    |
| **Open ports**                                                                                                                | **Bookmarks**                                                                                                 |
| ![Open ports with kill controls](packages/apps/cross/tauri/mobile/screenshots/09-ports.png)                                   | ![Bookmark tiles opened on the host browser](packages/apps/cross/tauri/mobile/screenshots/15-bookmarks-1.png) |

## Architecture

```
┌──────────────┐   WebSocket (JPEG frames + JSON input)   ┌──────────────────┐
│  Phone app   │ ───────────────────────────────────────▶ │ open-deck-server │
│ (Android/iOS)│ ◀─────────────────────────────────────── │  (Rust + Axum)   │
└──────────────┘                                          └────────┬─────────┘
                                                                    │ xcap + enigo
                                                          ┌─────────▼─────────┐
                                                          │   Your desktop    │
                                                          └───────────────────┘
```

Desktop companion apps (GTK4/libadwaita, SwiftUI, WinUI 3) are optional
front-ends that launch `open-deck-server`, display the pairing token, and render
a QR code for quick phone setup.

## Repository layout

| Path                                    | Component                                                    | Stack                                     |
| --------------------------------------- | ------------------------------------------------------------ | ----------------------------------------- |
| `crates/open-deck-server/`              | Companion server (screen capture + input injection)          | Rust, Axum, WebSocket, xcap, enigo        |
| `packages/apps/cross/tauri/mobile/`     | Web client (Vite) wrapped by Tauri for iOS/Android           | TypeScript, Vite, Tauri                   |
| `packages/apps/native/mobile/android/`  | Android client (native)                                      | Kotlin, Jetpack Compose, OkHttp WebSocket |
| `packages/apps/native/mobile/ios/`      | iOS client (native)                                          | Swift, SwiftUI, URLSessionWebSocketTask   |
| `packages/apps/native/desktop/linux/`   | Linux companion (server manager + QR)                        | Rust, GTK4, libadwaita                    |
| `packages/apps/native/desktop/macos/`   | macOS companion (server manager + QR)                        | Swift, SwiftUI                            |
| `packages/apps/native/desktop/windows/` | Windows companion (server manager + QR)                      | C#, WinUI 3 (Fluent)                      |
| `packages/apps/cross/tauri/desktop/`    | Desktop web console (server status, pairing, remote desktop) | TypeScript, Vite, Tauri                   |
| `packages/apps/cross/rune/`             | Native desktop console rebuilt from the Tauri reference      | Rust, Rune/rune-kit                       |
| `packages/landing/`                     | Project site, docs, and downloads                            | Next.js static export                     |
| `crates/open-deck-server/README.md`     | Wire protocol specification                                  | —                                         |

## Quick start

### 1. Run the server on your PC

```bash
cargo build --release -p open-deck-server   # from repo root
./target/release/open-deck-server            # prints a pairing token
./target/release/open-deck-server --port 47821 --fps 20 --quality 80
./target/release/open-deck-server --token MYTOKEN   # or OPENSDECK_TOKEN env
```

Note: the server needs OS permissions to work fully:

- **macOS**: _System Settings → Privacy & Security_ — grant **Screen Recording**
  (capture) and **Accessibility** (input injection) to the terminal/app running
  the server.
- **Windows**: no special permissions for capture; input injection works for
  standard users.
- **Linux (X11)**: works out of the box. On **Wayland**, screen capture depends
  on portal support; input injection works via libei/ydotool-style backends.

### 2. Connect a phone

- **Android**: open `packages/apps/native/mobile/android` in Android Studio, run
  on your old phone (same Wi-Fi). Enter the PC's LAN IP, port (`47821`), and
  pairing token.
- **iOS**: `cd packages/apps/native/mobile/ios && xcodegen generate`, open
  `OpenDeck.xcodeproj`, run on device/simulator. Same connection fields.
- **Web/Tauri**:
  `cd packages/apps/cross/tauri/mobile && pnpm install && pnpm tauri:android:dev`
  or `pnpm tauri:ios:dev` builds the Vite web client into a Tauri shell;
  `pnpm build` produces the web bundle that `make web` embeds into the server
  binary (`crates/open-deck-server/web/`).

### 3. Desktop companions (optional)

Each desktop app manages the server lifecycle for you:

- **Linux**: `cd packages/apps/native/desktop/linux && cargo build --release`
  (needs GTK4 + libadwaita dev packages). Expects `open-deck-server` on `PATH`.
- **macOS**:
  `cd packages/apps/native/desktop/macos && xcodegen generate && open OpenDeckMac.xcodeproj`.
  Put the `open-deck-server` binary in the app bundle Resources or on `PATH`.
- **Windows**: open `packages/apps/native/desktop/windows/OpenDeckWinUI.sln` in
  Visual Studio 2022 (Windows 11 SDK required). Place `open-deck-server.exe`
  next to the exe or on `PATH`.

## Protocol

See [`crates/open-deck-server/README.md`](crates/open-deck-server/README.md).
Summary: one WebSocket per client; server → client binary JPEG frames + JSON
hello/pong; client → server JSON mouse/keyboard/text messages.

The project site and hosted docs live at
<https://hieudoanm.github.io/open.deck/>.

## Development

```bash
# server (Cargo workspace: crates/open-deck-core + crates/open-deck-server)
cargo build -p open-deck-server && cargo test --workspace

# web client + embedded server bundle (from repo root)
make web   # packages/apps/cross/tauri/mobile vite build -> crates/open-deck-server/web/ (embedded via include_dir)
# edit packages/apps/cross/tauri/mobile/src, never the built files in crates/open-deck-server/web/

# landing site
pnpm install && pnpm lint && pnpm typecheck && pnpm --filter @opendeck/landing build
```

Clients connect to `ws://<host>:<port>/ws?token=<token>`; pairing links may
carry `tls_port=` for `wss://` secure mode, and `--tls-only` disables plaintext
entirely. The wire protocol is specified in
[`crates/open-deck-server/README.md`](crates/open-deck-server/README.md) and
mirrored by `crates/open-deck-core/src/protocol.rs` — update both together.

## Contributing

OpenDeck is local-first: no cloud relay, telemetry, accounts, or remote API —
treat pairing tokens like passwords and never commit real ones. Please read
[`CONTRIBUTING.md`](CONTRIBUTING.md) for the check commands and conventions.

## License

[MIT](LICENSE)
