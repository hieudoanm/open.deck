# 05 — Data Model

- **Pairing token** — random per-run (or `OPENSDECK_TOKEN`); required as
  `?token=` on `/ws`; treat like a password.
- **Video frames** — JPEG binary WebSocket frames; fps/quality set by
  server flags.
- **Control messages** — JSON text frames: input events (touch, mouse,
  keyboard, text) and session/control ops; schema in `server/README.md`
  and `server/src/protocol.rs`.
- **Pairing links** — may carry `tls_port=` to select secure transport.
- **Server config** — CLI flags: `--fps`, `--quality`, `--token`,
  `--tls-only`, bind address/port.
