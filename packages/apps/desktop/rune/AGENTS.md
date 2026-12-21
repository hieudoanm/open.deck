# packages/apps/desktop/rune

Native Rust OpenDeck desktop console built with Rune and rune-kit. This is a
port of the React/Tauri reference in `../tauri` to a non-webview desktop app,
with Linear-inspired dark, muted, minimal styling.

## Commands

```bash
cargo run
cargo test
cargo check
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
```

The crate is standalone (excluded from the root workspace) and has its own
committed `Cargo.lock`. `target/` is ignored. Rune and rune-kit are pinned to
the git revision in `Cargo.toml`; update both together.

Useful environment variables:

- `OPENDECK_HOST` (default `127.0.0.1`)
- `OPENDECK_PORT` (default `47821`)
- `OPENDECK_TOKEN`
- `OPENDECK_AUTOCONNECT=1` for smoke tests/launchers

## Structure

- `src/main.rs` — `AppSpec`, global key forwarding, clock/widgets polling.
- `src/state.rs` — connection/session state, view enum, text-edit models,
  timer state.
- `src/net.rs` — pairing-link parsing, QR generation, WebSocket worker,
  latest-wins JPEG decoder thread, HTTP polling/actions, IP/DNS helpers.
- `src/types.rs` — serde mirrors of server wire/API payloads.
- `src/theme.rs` — Linear-inspired palette built through rune-kit.
- `src/bookmarks.rs` — bookmark catalog ported from the Tauri reference.
- `src/widgets_net.rs` — public weather/crypto/stock/forex widget fetchers.
- `src/views/` — connect screen, console shell/sidebar, screen stream/input,
  overview, pairing/server, host admin, network, and tool surfaces.

## Conventions

- Wire protocol is `crates/open-deck-server/README.md`; client input is JSON
  text frames and screen output is binary JPEG frames. Do not invent a parallel
  protocol.
- Keep networking and JPEG decode off the UI thread. The frame decoder is
  latest-wins: drop stale queued frames rather than accumulating latency.
- The client hello must use integer `version: 1`; a string version silently
  fails server-side serde and leaves the device name empty.
- Rune views are synchronous and single-threaded. Push background results back
  through `AppHandle::update_if`, always checking `conn_id` so stale workers
  cannot mutate a newer connection.
- Do not log or commit real pairing tokens.
