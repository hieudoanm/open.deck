# AGENTS.md — crates/open-deck-core (`open-deck-core`)

Library surface shared by OpenDeck components: the wire protocol, the
pairing token store, and pure auth helpers. `open-deck-server` builds the
HTTP/WebSocket server on top of these; clients share the protocol types.

## Commands

```bash
cargo test -p open-deck-core
cargo clippy -p open-deck-core --all-targets -- -D warnings
cargo fmt -p open-deck-core -- --check
```

## Conventions

- The wire protocol is specified in `crates/open-deck-server/README.md` — keep `protocol.rs`
  in lockstep with it; update both together.
- Pairing tokens are secrets — never log or commit real tokens.
- Keep auth helpers pure (no I/O) so server and clients share them.
- Keep OpenDeck local-first: no cloud relay, telemetry, or remote API.

## Validation

`cargo test -p open-deck-core` + workspace clippy/fmt clean.
