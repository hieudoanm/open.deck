# Contributing to OpenDeck

Thanks for contributing to OpenDeck, a local-first companion that streams your
desktop to a phone and turns touches into mouse and keyboard input.

## Product boundary

OpenDeck is local-first. The phone talks to `open-deck-server` over a WebSocket
on the LAN; there is no account system, cloud relay, telemetry, or hosted API.
Do not add remote services or weaken the pairing-token model without an explicit
design discussion.

## Repository layout

- `crates/open-deck-server/` — Rust companion server (`open-deck-server`):
  screen capture, JPEG-over-WebSocket streaming, and input injection.
- `packages/apps/native/mobile/android/` — Kotlin + Jetpack Compose Android
  client.
- `packages/apps/native/mobile/ios/` — SwiftUI iOS client.
- `packages/apps/native/desktop/linux/` — GTK4/libadwaita companion that manages
  the server and shows QR pairing.
- `packages/apps/native/desktop/macos/` — SwiftUI companion for macOS.
- `packages/apps/native/desktop/windows/` — WinUI 3 companion for Windows.
- `packages/landing/` — Next.js static site for the project docs and downloads.
- `crates/open-deck-server/README.md` — normative wire protocol.

## Setup

```bash
git clone https://github.com/hieudoanm/open.deck.git
cd open.deck
pnpm install
```

Component prerequisites:

- Rust stable for `crates/open-deck-server/` and
  `packages/apps/native/desktop/linux/`.
- JDK 17+ and the Android SDK for `packages/apps/native/mobile/android/`.
- Xcode 16+ for `packages/apps/native/mobile/ios/` and
  `packages/apps/native/desktop/macos/`.
- .NET 8 SDK on Windows for `packages/apps/native/desktop/windows/`.
- GTK4/libadwaita development packages for `packages/apps/native/desktop/linux/`
  on Linux.

## Checks

Run the checks for every component you touch:

```bash
# Rust workspace (crates/)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p open-deck-server

# Landing site
pnpm --filter @open.deck/landing typecheck
pnpm --filter @open.deck/landing lint
pnpm --filter @open.deck/landing build

# Android
cd packages/apps/native/mobile/android
./gradlew lint testDebugUnitTest assembleDebug

# iOS
cd packages/apps/native/mobile/ios
xcodebuild -project OpenDeck.xcodeproj -scheme OpenDeck \
  -destination 'generic/platform=iOS Simulator' \
  -configuration Debug CODE_SIGNING_ALLOWED=NO build

# macOS companion
cd packages/apps/native/desktop/macos
xcodebuild -project OpenDeckMac.xcodeproj -scheme OpenDeckMac \
  -configuration Debug CODE_SIGNING_ALLOWED=NO build

# Linux companion (Linux only)
cd packages/apps/native/desktop/linux
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo check

# Windows companion (Windows only)
cd packages/apps/native/desktop/windows
dotnet build OpenDeckWinUI/OpenDeckWinUI.csproj -c Release
```

## Conventions

- Keep the wire protocol stable: update `crates/open-deck-server/README.md` and
  `crates/open-deck-core/src/protocol.rs` together, and keep clients compatible.
- Screen frames are JPEG binary WebSocket frames; control messages are JSON text
  frames. `mouse_move` coordinates are absolute desktop pixels.
- Treat pairing tokens like passwords. Never log, commit, screenshot, or embed
  real tokens in docs/tests.
- The server binds `0.0.0.0` by default so LAN phones can connect; document any
  change that affects exposure or authentication.
- Use the existing platform UI/tooling conventions for each component rather
  than introducing a shared UI framework.
- Keep commits in Conventional Commits format; CI enforces commitlint on the
  commit-msg hook when hooks are installed.

## License

By contributing, you agree that your contributions will be licensed under the
repository license in [`LICENSE`](LICENSE) (MIT).
