# 06 — API Specification

## WebSocket protocol

Endpoint: `ws://<host>:<port>/ws?token=<token>` (or `wss://` when paired via
`tls_port=`).

- **Video:** JPEG binary frames, server→client.
- **Control:** JSON text frames both directions — input events
  (touch/mouse/keyboard/text) client→server; session/control ops.
- **Spec:** `crates/open-deck-server/README.md` is normative;
  `crates/open-deck-core/src/protocol.rs` mirrors it — update both together.

## Server CLI

`open-deck-server` flags: `--fps`, `--quality`, `--token`/`OPENSDECK_TOKEN`,
`--tls-only`, bind/port options — see `server --help`.

## Client surfaces

- `packages/apps/cross/tauri/mobile` — Vite React app (also Tauri-wrapped).
- Native apps: `packages/apps/native/mobile/ios` (SwiftUI),
  `packages/apps/native/mobile/android` (Kotlin/Compose).
- Desktop companions: `packages/apps/desktop/{native,web}`.
