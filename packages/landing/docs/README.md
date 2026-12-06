# OpenDeck documentation

**OpenDeck** turns an old phone into a "Stream Deck"-style companion for your
PC. A small Rust server on your desktop captures the screen and injects input;
the phone app shows the live desktop and turns touches into mouse and keyboard
events — all over a single WebSocket on your local network.

## Sections

- **Getting started** — install the server and apps, pair your phone.
- **Concepts** — how capture, streaming and input injection fit together.
- **Guides** — server flags plus per-platform guides for the desktop companions
  (macOS, Linux, Windows), the desktop web console, and phone apps (mobile web
  PWA, Android, iOS); also TLS, actions and troubleshooting.
- **API reference** — token auth/scopes and the full REST endpoint list.

## Components

| Component          | What it is                                                                                     |
| ------------------ | ---------------------------------------------------------------------------------------------- |
| `open-deck-server` | Rust server (`crates/open-deck-server/`) — screen capture + WS stream + input injection        |
| Android app        | Kotlin app (`packages/apps/mobile/native/android`) — the phone client                          |
| iOS app            | SwiftUI app (`packages/apps/mobile/native/ios`) — the phone client                             |
| macOS app          | SwiftUI companion (`packages/apps/desktop/native/macos`) — runs the server, shows a pairing QR |
| Linux app          | GTK4/libadwaita companion (`packages/apps/desktop/native/linux`)                               |
| Windows app        | WinUI companion (`packages/apps/desktop/native/windows`)                                       |
| Desktop web        | Browser/Tauri console (`packages/apps/desktop/web`) — stream, pairing QR, server admin         |

## Interfaces

| Interface   | What it is                                                                                                                        |
| ----------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Phone app   | Live desktop view + touch/keyboard input                                                                                          |
| Desktop app | Companion app with QR pairing                                                                                                     |
| Web console | Browser or Tauri build of `packages/apps/desktop/web` — remote desktop + server admin over the same API                           |
| Server CLI  | `open-deck-server` with `--port`, `--fps`, `--quality`, …                                                                         |
| Protocol    | Documented WebSocket + JSON ([PROTOCOL.md](https://github.com/hieudoanm/open.deck/blob/master/crates/open-deck-server/README.md)) |
| REST API    | Token-gated JSON endpoints — [reference](api-reference/endpoints.md)                                                              |

## Platforms

- **Desktop server:** Windows, macOS, Linux
- **Phone client:** Android, iOS
