# 01 — Requirements

## Functional requirements

- **FR-1** Server streams the host desktop as JPEG frames over a single
  WebSocket (`--fps`, `--quality` configurable).
- **FR-2** Full input back-channel: touch, mouse, keyboard, text injected into
  the host (`xcap` capture + `enigo` input).
- **FR-3** Pairing token auth: server prints a token (or `OPENSDECK_TOKEN`);
  desktop companions render it as a QR code.
- **FR-4** Clients connect via `ws://<host>:<port>/ws?token=<token>`; pairing
  links may carry `tls_port=` for wss/https secure mode; `--tls-only` disables
  plaintext.
- **FR-5** Web client (`packages/apps/cross/tauri/mobile`) wrapped by Tauri for
  iOS/Android; native iOS (SwiftUI) and Android (Kotlin/Compose) apps.
- **FR-6** Desktop companions: macOS SwiftUI, Linux GTK4, Windows WinUI 3,
  web/Tauri console — manage server lifecycle.
- **FR-7** Cross-platform server: Windows, Linux, macOS.
- **FR-8** Landing site → GitHub Pages.

## Non-functional requirements

- **NFR-1** Local-first: no cloud relay, telemetry, accounts, or remote API;
  treat pairing tokens like passwords — never commit real tokens.
- **NFR-2** Low-latency streaming target over LAN.
- **NFR-3** Server: `cargo fmt`/`clippy -D warnings`/`test` clean; web UI:
  `pnpm build` clean.
- **NFR-4** Wire protocol is specified in `crates/open-deck-server/README.md`;
  `crates/open-deck-core/src/protocol.rs` mirrors it — update both together.
