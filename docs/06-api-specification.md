# 06 — API Specification

## WebSocket protocol

Endpoint: `ws://<host>:<port>/ws?token=<token>` (or `wss://` when paired
via `tls_port=`).

- **Video:** JPEG binary frames, server→client.
- **Control:** JSON text frames both directions — input events
  (touch/mouse/keyboard/text) client→server; session/control ops.
- **Spec:** `server/README.md` is normative; `server/src/protocol.rs`
  mirrors it — update both together.

## Server CLI

`open-deck-server` flags: `--fps`, `--quality`, `--token`/`OPENSDECK_TOKEN`,
`--tls-only`, bind/port options — see `server --help`.

## Client surfaces

- `mobile/web` — Vite React app (also Tauri-wrapped).
- Native apps: `mobile/ios` (SwiftUI), `mobile/android` (Kotlin/Compose).
- Desktop companions: `desktop/{macos,linux,windows,web}`.
