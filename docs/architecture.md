# Architecture — open.deck

## Components

| Path                            | Role                                                                      |
| ------------------------------- | ------------------------------------------------------------------------- |
| `crates/open-deck-server/`      | Rust Axum server: WS endpoint, xcap capture, enigo input, embedded web UI |
| `packages/apps/mobile/web/`     | React+Vite client (Tauri-wrapped for mobile)                              |
| `packages/apps/mobile/ios`      | Native iOS app (SwiftUI, xcodegen)                                        |
| `packages/apps/mobile/android`  | Native Android app (Kotlin/Compose, gradlew)                              |
| `packages/apps/desktop/macos`   | macOS companion (SwiftUI)                                                 |
| `packages/apps/desktop/linux`   | Linux companion (GTK4/libadwaita, cargo)                                  |
| `packages/apps/desktop/windows` | Windows companion (WinUI 3, dotnet)                                       |
| `packages/apps/desktop/web`     | Browser/Tauri console                                                     |
| `packages/landing`              | Next.js site → GitHub Pages                                               |

## Protocol

`ws://<host>:<port>/ws?token=<token>` — JPEG binary frames (video) +
JSON text frames (control/input). Spec: `crates/open-deck-server/README.md`;
implementation: `crates/open-deck-core/src/protocol.rs`.

## Key decisions

- Single WS carries both directions; no separate control channel.
- Server embeds the web client (`include_dir`) — one binary serves UI+API.
- Token pairing + optional `tls_port`/`--tls-only` for secure mode.
- Strict local-first: LAN only, no relay/accounts/telemetry.
