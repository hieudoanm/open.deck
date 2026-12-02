# Agent notes

## Structure

- `crates/open-deck-server/` — Rust server (`open-deck-server`): WS protocol + embedded web
- `packages/apps/mobile/web/` — React+Vite web UI (also Tauri-wrapped for mobile)
- `packages/apps/desktop/` — native companions: `macos/` (SwiftUI), `linux/` (GTK4),
  `windows/` (WinUI), `web/` (browser/Tauri console)
- `packages/apps/mobile/{ios,android}` — native mobile apps
- `packages/landing/` — Next.js site → GitHub Pages
- `assets/` — branding/demo sources

## Commands

- Server: `cargo build -p open-deck-server` from repo root (verify: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`)
- Web UI: `cd packages/apps/mobile/web && pnpm install && pnpm build`, then copy `dist/` to `crates/open-deck-server/web/` (`make web` does both). `crates/open-deck-server/web/` is Vite build output embedded into the server binary via `include_dir` — edit source in `packages/apps/mobile/web/src`, never the built files.
- Tauri-wrapped web UI: `cd packages/apps/mobile/web && pnpm tauri:ios:dev` / `pnpm tauri:android:dev` locally; `*:build` is CI/release only (iOS project already generated under `src-tauri/gen/apple`; Android needs SDK/NDK then `pnpm tauri:android:init` — see `packages/apps/mobile/web/README.md`).
- Landing site: `pnpm install && pnpm lint && pnpm typecheck && pnpm --filter @opendeck/landing build`
- iOS app: `cd packages/apps/mobile/ios && xcodegen generate && xcodebuild -project OpenDeck.xcodeproj -scheme OpenDeck -destination 'generic/platform=iOS Simulator' -configuration Debug build CODE_SIGNING_ALLOWED=NO`
- macOS app: `cd packages/apps/desktop/macos && xcodegen generate && xcodebuild -project OpenDeckMac.xcodeproj -scheme OpenDeckMac -configuration Debug build CODE_SIGNING_ALLOWED=NO`
- Linux GTK app: `cd packages/apps/desktop/linux && cargo build` — requires GTK4/libadwaita system deps; cannot build on macOS.
- Android: `cd packages/apps/mobile/android && ./gradlew assembleDebug` — requires Android SDK (not installed on this machine as of 2026-11).
- Windows: `dotnet build packages/apps/desktop/windows/OpenDeckWinUI/OpenDeckWinUI.csproj -c Release -p:Platform=x64` on Windows.

## Conventions

- Wire protocol is specified in `crates/open-deck-server/README.md`; `crates/open-deck-core/src/protocol.rs`
  mirrors it — update both together.
- Mobile/desktop clients talk to `ws://<host>:<port>/ws?token=<token>` by
  default; pairing links may carry `tls_port=` for wss/https secure mode
  (server `--tls-only` disables plaintext entirely).
- Server prints a random pairing token unless `--token`/`OPENSDECK_TOKEN` is set.
- Screen frames are JPEG binary WS frames; control messages are JSON text frames.
- Keep OpenDeck local-first: no cloud relay, telemetry, accounts, or remote API.
  Treat pairing tokens like passwords and never commit real tokens.
- Git hooks (when installed): `.husky/pre-commit` runs lint-staged and
  `.husky/commit-msg` runs commitlint; see `CONTRIBUTING.md` for checks.
