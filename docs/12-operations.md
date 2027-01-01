# 12 — Operations

See `crates/open-deck-server/README.md` (protocol) and
`crates/open-deck-server/AGENTS.md` (conventions).

- **Protocol parity:** `crates/open-deck-server/README.md` ↔
  `crates/open-deck-core/src/protocol.rs` — update together; it's the contract
  all clients implement.
- **Token hygiene:** pairing tokens are passwords — never commit real tokens;
  server generates random ones unless `OPENSDECK_TOKEN` set.
- **Embedded UI:** edit `packages/apps/cross/tauri/mobile/src`, run `make web` —
  never edit `crates/open-deck-server/web/` build output directly.
- **Local-first invariant:** no cloud relay/telemetry/accounts — keep it.
- **Platform builds:** GTK4 needs system deps (no macOS build); Android needs
  SDK/NDK; iOS needs Xcode — see `AGENTS.md` for per-platform verify commands.
- **Rollback:** release artifacts immutable; protocol changes need client
  coordination.

---

## Build & verify

```bash
cargo build --workspace
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd packages/apps/cross/tauri/mobile && pnpm install && pnpm build   # then: make web (copies dist → crates/open-deck-server/web)
pnpm install && pnpm lint && pnpm typecheck && pnpm --filter @open.deck/landing build
```

Platform builds (see `AGENTS.md` for exact commands):

- iOS: `xcodegen generate && xcodebuild …`
- macOS: `xcodegen generate && xcodebuild …`
- Linux GTK: `cargo build` (needs GTK4/libadwaita; no macOS)
- Android: `./gradlew assembleDebug` (needs SDK/NDK)
- Windows: `dotnet build …OpenDeckWinUI.csproj`

## Run

Start the server → it prints a pairing token (+ QR on desktop companions).
Clients connect `ws://<host>:<port>/ws?token=<token>`.

## Debugging

- Protocol issues: compare `crates/open-deck-server/README.md` with
  `protocol.rs`.
- Client won't connect: verify token, host/port, and `tls_port=` links for
  secure mode.
- Input not registering: check `enigo` permissions on the host OS.
