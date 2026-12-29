# 04 — Architecture

See `crates/open-deck-server/README.md` for the wire protocol and
`crates/open-deck-server/AGENTS.md` for conventions.

## Components

```
┌─ crates/open-deck-server/ (Rust, Axum) ──────────────────────────────┐
│ xcap capture → JPEG frames ─┐                      │
│ enigo input injection ◄─────┤ WS /ws?token=<token> │
│ embedded web UI (include_dir)                      │
└──────────────────────────────┼──────────────────────┘
        ws://host:port/ws?token=… (LAN only)
        ┌──────────┬──────────┬──────────┐
   packages/apps/cross/tauri/mobile   packages/apps/native/mobile/ios  packages/apps/native/mobile/android  packages/apps/desktop/* (companions)
   (React+Vite, Tauri-wrapped for mobile; native SwiftUI/Kotlin)
```

## Key decisions

- **Single WebSocket:** JPEG binary frames for video, JSON text frames for
  control — one connection carries both directions.
- **Token pairing:** random token (or `OPENSDECK_TOKEN`); pairing links may add
  `tls_port=` for secure mode.
- **Embedded web UI:** `packages/apps/cross/tauri/mobile` builds to
  `crates/open-deck-server/web/` via `make web`; `include_dir` embeds it — the
  server binary serves the client.
- **No cloud:** direct LAN WS; nothing leaves the network.
- **Protocol mirrored:** `crates/open-deck-server/README.md` spec ↔
  `crates/open-deck-core/src/ protocol.rs` — update together.

---

## Components

| Path                                   | Role                                                                      |
| -------------------------------------- | ------------------------------------------------------------------------- |
| `crates/open-deck-server/`             | Rust Axum server: WS endpoint, xcap capture, enigo input, embedded web UI |
| `packages/apps/cross/tauri/mobile/`    | React+Vite client (Tauri-wrapped for mobile)                              |
| `packages/apps/native/mobile/ios`      | Native iOS app (SwiftUI, xcodegen)                                        |
| `packages/apps/native/mobile/android`  | Native Android app (Kotlin/Compose, gradlew)                              |
| `packages/apps/native/desktop/macos`   | macOS companion (SwiftUI)                                                 |
| `packages/apps/native/desktop/linux`   | Linux companion (GTK4/libadwaita, cargo)                                  |
| `packages/apps/native/desktop/windows` | Windows companion (WinUI 3, dotnet)                                       |
| `packages/apps/cross/tauri/desktop`    | Browser/Tauri console                                                     |
| `packages/apps/cross/rune`             | Native Rust/Rune console                                                  |
| `packages/landing`                     | Next.js site → GitHub Pages                                               |

## Protocol

`ws://<host>:<port>/ws?token=<token>` — JPEG binary frames (video) + JSON text
frames (control/input). Spec: `crates/open-deck-server/README.md`;
implementation: `crates/open-deck-core/src/protocol.rs`.

## Key decisions

- Single WS carries both directions; no separate control channel.
- Server embeds the web client (`include_dir`) — one binary serves UI+API.
- Token pairing + optional `tls_port`/`--tls-only` for secure mode.
- Strict local-first: LAN only, no relay/accounts/telemetry.
