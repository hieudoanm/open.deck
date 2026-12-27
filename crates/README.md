# crates/ — open.deck Rust workspace

The Rust workspace behind OpenDeck — the WebSocket remote-desktop server and the
protocol/core types mirrored by every client.

Members of the root Cargo workspace. Clients (CLI, desktop, extensions, landing)
never reimplement shared logic — they consume these crates.

| Crate                                   | Kind                        | Purpose                                                                         |
| --------------------------------------- | --------------------------- | ------------------------------------------------------------------------------- |
| [`open-deck-core`](open-deck-core/)     | library                     | OpenDeck wire protocol, pairing-token store, and auth helpers                   |
| [`open-deck-server`](open-deck-server/) | binary (`open-deck-server`) | OpenDeck companion server: streams your desktop to your phone and injects input |

## Layering

```
open-deck-server ──▶ open-deck-core
```

`open-deck-core` owns the shared logic; consumers stay thin shells over it.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p open-deck-server           # start the server
```

The Rune desktop app under `packages/apps/desktop/rune` is deliberately
**excluded** from this workspace — it pins the Rune framework by git revision
and carries its own lockfile.
