# open-deck-core

Shared wire protocol, pairing token store, and auth helpers for OpenDeck.
Pure library — no I/O, no network, no cloud relay.

## Purpose

`open-deck-core` is the library surface shared by OpenDeck components. It
provides:

- **Wire protocol** — message types for the OpenDeck WS/HTTP protocol
- **Pairing token store** — token generation, validation, persistence
- **Auth helpers** — pure functions (no I/O) shared by server and clients

`open-deck-server` builds the HTTP/WebSocket server on top of these;
clients share the protocol types.

## Conventions

- The wire protocol is specified in
  `crates/open-deck-server/README.md` — keep `protocol.rs` in lockstep with
  it; update both together.
- Pairing tokens are secrets — never log or commit real tokens.
- Keep auth helpers pure (no I/O) so server and clients share them.
- Keep OpenDeck local-first: no cloud relay, telemetry, or remote API.

## Commands

```bash
cargo test -p open-deck-core
cargo clippy -p open-deck-core --all-targets -- -D warnings
cargo fmt -p open-deck-core -- --check
```

## Validation

`cargo test -p open-deck-core` + workspace clippy/fmt clean.

See [`AGENTS.md`](AGENTS.md) for the full implementation contract.
