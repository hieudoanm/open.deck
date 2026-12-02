# 12 — Operations

See `server/README.md` (protocol) and `server/AGENTS.md` (conventions).

- **Protocol parity:** `server/README.md` ↔ `server/src/protocol.rs` —
  update together; it's the contract all clients implement.
- **Token hygiene:** pairing tokens are passwords — never commit real
  tokens; server generates random ones unless `OPENSDECK_TOKEN` set.
- **Embedded UI:** edit `mobile/web/src`, run `make web` — never edit
  `server/web/` build output directly.
- **Local-first invariant:** no cloud relay/telemetry/accounts — keep it.
- **Platform builds:** GTK4 needs system deps (no macOS build); Android
  needs SDK/NDK; iOS needs Xcode — see `AGENTS.md` for per-platform
  verify commands.
- **Rollback:** release artifacts immutable; protocol changes need
  client coordination.
