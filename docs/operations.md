# Operations — open.deck

## Build & verify

```bash
cargo build --workspace
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd packages/apps/mobile/web && pnpm install && pnpm build   # then: make web (copies dist → crates/open-deck-server/web)
pnpm install && pnpm lint && pnpm typecheck && pnpm --filter @opendeck/landing build
```

Platform builds (see `AGENTS.md` for exact commands):

- iOS: `xcodegen generate && xcodebuild …`
- macOS: `xcodegen generate && xcodebuild …`
- Linux GTK: `cargo build` (needs GTK4/libadwaita; no macOS)
- Android: `./gradlew assembleDebug` (needs SDK/NDK)
- Windows: `dotnet build …OpenDeckWinUI.csproj`

## Run

Start the server → it prints a pairing token (+ QR on desktop
companions). Clients connect `ws://<host>:<port>/ws?token=<token>`.

## Debugging

- Protocol issues: compare `crates/open-deck-server/README.md` with `protocol.rs`.
- Client won't connect: verify token, host/port, and `tls_port=` links
  for secure mode.
- Input not registering: check `enigo` permissions on the host OS.
