# packages/apps/mobile/

Phone/tablet clients for OpenDeck — the "Stream Deck" side of the product. All
of them speak the same WebSocket protocol as `open-deck-server`; the normative
spec is `crates/open-deck-server/README.md` (mirrored by
`crates/open-deck-core/src/protocol.rs`).

## Structure

- `native/android/` — Kotlin + Jetpack Compose + OkHttp WebSocket (`AGENTS.md`
  inside)
- `native/ios/` — SwiftUI + URLSessionWebSocketTask, xcodegen-generated project
  (`AGENTS.md` inside)
- `tauri/` — React 19 + Vite + Tailwind dashboard, also the Tauri mobile shell
  and the `packages/apps/cross/tauri/dist` build embedded into the server binary
  (`AGENTS.md` inside)

## Commands

Build/test commands live in each subdirectory's `AGENTS.md`/`README.md`. The
shared web build is `make web` from the repo root (builds
`packages/apps/cross/tauri/dist` → `crates/open-deck-server/web/`).

## Conventions

- Wire protocol is the contract — `crates/open-deck-server/README.md` and
  `crates/open-deck-core/src/protocol.rs` are normative; update both together.
  Client → server is JSON text frames; server → client is JSON text
  (`hello`/`pong`/`stats`/`error`) plus binary JPEG frames.
- `mouse_move` takes absolute desktop pixels — scale via the `hello` frame's
  `desktop_*`/`stream_*` fields.
- Pairing links are `opendeck://connect?host=…&port=…&tls_port=…&token=…`;
  `tls_port` (the server's `--tls-port`, default `--port + 1`) switches the app
  to secure mode: `wss://`/`https://` on that port, trusting the self-signed CA
  the user installs from `/opendeck-cert.cer`. Old links without `tls_port` keep
  working over `ws://`/`http://`.
- `hello.scope` reports the token's permission (`full`/`view`); `view` tokens
  get the stream + `GET /status` only — input messages are rejected server-side,
  so clients should hide/disable input UI when `scope=="view"`.
- iOS ↔ Android feature parity is a goal; document platform gaps in the
  subdirectory READMEs rather than silently diverging.
- Treat pairing tokens as secrets — never log them or commit real ones.
