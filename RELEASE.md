## OpenDeck — latest build

OpenDeck turns an old phone or a browser tab into a "Stream Deck"-style
companion for your PC: a Rust server streams the desktop over WebSocket and
injects touch/keyboard input back into the session. Every client below talks to
the same `open-deck-server` — pick whichever fits.

### Downloads

All files are attached to this release. Grab the ones you need:

#### Server — `open-deck-server`

The companion process that captures the screen and brokers client connections.
Embed-free single binaries; the web UI is compiled in. Source:
[`crates/open-deck-server/`](https://github.com/hieudoanm/open.deck/tree/master/crates/open-deck-server).

| Platform            | Asset                                |
| ------------------- | ------------------------------------ |
| Linux x86_64        | [linux][dl-server-linux]             |
| Linux ARM64         | [linux-arm][dl-server-linux-arm]     |
| macOS Apple Silicon | [apple-silicon][dl-server-macos-arm] |
| macOS Intel         | [intel][dl-server-macos-intel]       |
| Windows x86_64      | [windows][dl-server-windows]         |
| Windows ARM64       | [windows-arm][dl-server-windows-arm] |

#### Native desktop companions

Standalone GUI front-ends that find (or spawn) the server for you — pairing QR,
status, and remote control without a phone.

| Platform          | Asset                       | Notes                    |
| ----------------- | --------------------------- | ------------------------ |
| Linux (GTK4)      | [binary][dl-desktop-linux]  | `chmod +x` first         |
| macOS (SwiftUI)   | [dmg][dl-desktop-macos-dmg] | drag app to Applications |
| Windows (WinUI 3) | [exe][dl-desktop-windows]   | x64                      |

#### Mobile — native clients

| Platform | Asset                    | Notes                                     |
| -------- | ------------------------ | ----------------------------------------- |
| Android  | [apk][dl-mobile-android] | debug build; allow "install unknown apps" |
| iOS      | [app.zip][dl-mobile-ios] | unsigned simulator build; run via Xcode   |

#### Mobile — Tauri web clients

Same UI as `packages/apps/cross/tauri/mobile`, wrapped as installable apps.

| Platform | Asset                              | Notes                                  |
| -------- | ---------------------------------- | -------------------------------------- |
| Android  | [apk][dl-mobile-web-android]       | Tauri shell around the web dashboard   |
| iOS      | [xcarchive.zip][dl-mobile-web-ios] | unsigned; open in Xcode to sign/deploy |

#### Desktop web console — Tauri builds

[`packages/apps/cross/tauri/desktop`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/cross/tauri/desktop)
— the browser port of the desktop companions, wrapped as installable desktop
apps via Tauri. Unsigned builds; the `.app`/`.msi` may need a right-click → Open
on first launch.

| Platform            | Asset                                                                                                                     | Notes                      |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| macOS Apple Silicon | [dmg][dl-desktop-web-mac-arm]                                                                                             | drag app to Applications   |
| macOS Intel         | [dmg][dl-desktop-web-mac-x64]                                                                                             |                            |
| Windows x86_64      | [msi][dl-desktop-web-win-msi] / [setup.exe][dl-desktop-web-win-exe]                                                       |                            |
| Windows ARM64       | [msi][dl-desktop-web-win-arm-msi] / [setup.exe][dl-desktop-web-win-arm-exe]                                               |                            |
| Linux x86_64        | [AppImage][dl-desktop-web-linux-appimage] / [deb][dl-desktop-web-linux-deb] / [rpm][dl-desktop-web-linux-rpm]             | AppImage: `chmod +x` first |
| Linux ARM64         | [AppImage][dl-desktop-web-linux-arm-appimage] / [deb][dl-desktop-web-linux-arm-deb] / [rpm][dl-desktop-web-linux-arm-rpm] | AppImage: `chmod +x` first |

### Quick start

```sh
open-deck-server --port 47821
```

Useful flags — each on its own line:

- `--bind <addr>` — interface to listen on (default: all interfaces).
- `--port <n>` — WebSocket/HTTP port (default `47821`).
- `--tls-port <n>` — HTTPS port for the web UI (default `--port + 1`).
- `--fps <n>` — screen capture frame rate.
- `--quality <n>` — JPEG quality of streamed frames.
- `--max-width <px>` — downscale frames wider than this (default `1280`).
- `--token <t>` / `OPENSDECK_TOKEN` — fixed pairing token; otherwise a random
  24-character token is printed on startup.
- `--tui` — interactive terminal UI instead of the startup banner.
- `--tls-only` — disable the plaintext `ws://` listener (clients use `wss://`).

TLS is always on for the web UI; the self-signed cert is served at
`/opendeck-cert.cer`. Full flag reference:
[`crates/open-deck-server/README.md`](https://github.com/hieudoanm/open.deck/blob/master/crates/open-deck-server/README.md).

The server prints a pairing token plus the WebSocket URL:

```text
ws://<this-pc>:47821/ws?token=<token>
```

Pair any client with the LAN address and token — or paste the QR/`opendeck://`
link the desktop apps and server UI show.

### What's inside

- **Server** (`crates/open-deck-server/`) — Rust + Axum: screen capture,
  WebSocket fan-out, input injection, clipboard history, host controls,
  ports/apps/process management, workspaces, TLS, optional TUI.
  [`README`](https://github.com/hieudoanm/open.deck/blob/master/crates/open-deck-server/README.md)
  ·
  [`AGENTS.md`](https://github.com/hieudoanm/open.deck/blob/master/crates/open-deck-server/AGENTS.md)
- **Web dashboard** (`packages/apps/cross/tauri/mobile/`, embedded in the server
  binary) — React + Vite: stream view, system stats, clock suite, world clock,
  converter, bookmarks, DNS/IP tools, NFC (Android), workspaces.
  [`packages/apps/cross/tauri/mobile`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/cross/tauri/mobile)
- **Desktop web console** (`packages/apps/cross/tauri/desktop/`) — same surface
  as a desktop web app.
- **Native companions** — one app per platform, each with its own README:
  [`packages/apps/native/desktop/linux`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/native/desktop/linux)
  ·
  [`packages/apps/native/desktop/macos`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/native/desktop/macos)
  ·
  [`packages/apps/native/desktop/windows`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/native/desktop/windows)
  ·
  [`packages/apps/native/mobile/ios`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/native/mobile/ios)
  ·
  [`packages/apps/native/mobile/android`](https://github.com/hieudoanm/open.deck/tree/master/packages/apps/native/mobile/android)
- **Tauri wrappers** — `packages/apps/cross/tauri/mobile/src-tauri` produces the
  installable Android/iOS builds above;
  `packages/apps/cross/tauri/desktop/src-tauri` produces the desktop bundles
  above.

### Documentation

- [README](https://github.com/hieudoanm/open.deck#readme)
- [Protocol spec](https://github.com/hieudoanm/open.deck/blob/master/crates/open-deck-server/README.md#protocol)
- [Server docs](https://github.com/hieudoanm/open.deck/tree/master/crates/open-deck-server)
- [Contributing](https://github.com/hieudoanm/open.deck/blob/master/CONTRIBUTING.md)
- [Landing site & docs](https://hieudoanm.github.io/open.deck/docs/)

### Download links

[dl-server-linux]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-x86_64-unknown-linux-gnu
[dl-server-linux-arm]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-aarch64-unknown-linux-gnu
[dl-server-macos-arm]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-aarch64-apple-darwin
[dl-server-macos-intel]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-x86_64-apple-darwin
[dl-server-windows]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-x86_64-pc-windows-msvc.exe
[dl-server-windows-arm]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-aarch64-pc-windows-msvc.exe
[dl-desktop-linux]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-native-linux-open-deck
[dl-desktop-macos-dmg]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-native-macos-open-deck.dmg
[dl-desktop-windows]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-native-windows-open-deck.exe
[dl-mobile-android]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-native-android-open-deck.apk
[dl-mobile-ios]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-native-ios-open-deck.app.zip
[dl-mobile-web-android]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-web-android-open-deck.apk
[dl-mobile-web-ios]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-web-ios-open-deck.xcarchive.zip
[dl-desktop-web-mac-arm]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-macos-arm64-open-deck.dmg
[dl-desktop-web-mac-x64]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-macos-x64-open-deck.dmg
[dl-desktop-web-win-msi]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-windows-x64-open-deck.msi
[dl-desktop-web-win-exe]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-windows-x64-open-deck-setup.exe
[dl-desktop-web-linux-appimage]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-linux-x64-open-deck.AppImage
[dl-desktop-web-linux-deb]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-linux-x64-open-deck.deb
[dl-desktop-web-linux-rpm]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-linux-x64-open-deck.rpm
[dl-desktop-web-win-arm-msi]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-windows-arm64-open-deck.msi
[dl-desktop-web-win-arm-exe]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-windows-arm64-open-deck-setup.exe
[dl-desktop-web-linux-arm-appimage]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-linux-arm64-open-deck.AppImage
[dl-desktop-web-linux-arm-deb]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-linux-arm64-open-deck.deb
[dl-desktop-web-linux-arm-rpm]:
  https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-web-linux-arm64-open-deck.rpm
