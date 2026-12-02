# Architecture — open.deck

## Components

| Path               | Role                                                                      |
| ------------------ | ------------------------------------------------------------------------- |
| `server/`          | Rust Axum server: WS endpoint, xcap capture, enigo input, embedded web UI |
| `mobile/web/`      | React+Vite client (Tauri-wrapped for mobile)                              |
| `mobile/ios`       | Native iOS app (SwiftUI, xcodegen)                                        |
| `mobile/android`   | Native Android app (Kotlin/Compose, gradlew)                              |
| `desktop/macos`    | macOS companion (SwiftUI)                                                 |
| `desktop/linux`    | Linux companion (GTK4/libadwaita, cargo)                                  |
| `desktop/windows`  | Windows companion (WinUI 3, dotnet)                                       |
| `desktop/web`      | Browser/Tauri console                                                     |
| `packages/landing` | Next.js site → GitHub Pages                                               |

## Protocol

`ws://<host>:<port>/ws?token=<token>` — JPEG binary frames (video) +
JSON text frames (control/input). Spec: `server/README.md`;
implementation: `server/src/protocol.rs`.

## Key decisions

- Single WS carries both directions; no separate control channel.
- Server embeds the web client (`include_dir`) — one binary serves UI+API.
- Token pairing + optional `tls_port`/`--tls-only` for secure mode.
- Strict local-first: LAN only, no relay/accounts/telemetry.
