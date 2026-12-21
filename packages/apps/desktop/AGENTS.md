# packages/apps/desktop/

Desktop companions for OpenDeck. The native launchers locate (or bundle) the
`open-deck-server` binary from `crates/open-deck-server/`, launch it, and show
the pairing token — usually as a QR code the phone app scans. The console
variants connect to an already-running server over the wire protocol. The
normative wire protocol lives in `crates/open-deck-server/README.md` (Protocol
section), mirrored by `crates/open-deck-core/src/protocol.rs`.

## Structure

| Directory         | Platform          | Stack                                     |
| ----------------- | ----------------- | ----------------------------------------- |
| `native/macos/`   | macOS 14+         | SwiftUI (SwiftPM + xcodegen)              |
| `native/linux/`   | Linux             | Rust + GTK4/libadwaita                    |
| `native/windows/` | Windows           | WinUI 3 (.NET 8, unpackaged)              |
| `tauri/`          | Browser + desktop | React 19 + Vite + Tauri v2 (`src-tauri/`) |
| `rune/`           | Native desktop    | Rust + Rune/rune-kit, no webview          |

The actual streaming/input logic lives in `crates/open-deck-server/`; the
native companions are launchers + pairing UX. `tauri/` is the React/Tauri
reference console. `rune/` is the native Rust console rebuilt from that
reference with Linear-inspired styling; it talks directly to the WebSocket and
HTTP APIs without a browser shell.

## Commands

```bash
# macOS
cd packages/apps/desktop/native/macos && swift build        # or: xcodegen generate && open OpenDeckMac.xcodeproj

# Linux (needs GTK4/libadwaita dev packages)
cd packages/apps/desktop/native/linux && cargo build --release

# Windows
cd packages/apps/desktop/native/windows && dotnet build OpenDeckWinUI.sln -c Release

# React console + Tauri shell
cd packages/apps/desktop/tauri && pnpm install && pnpm dev        # vite dev, port 5174
cd packages/apps/desktop/tauri && pnpm tauri:dev                  # Tauri desktop shell
cd packages/apps/desktop/tauri/src-tauri && cargo check           # Rust shell checks

# Native Rune console (standalone crate outside the workspace)
cd packages/apps/desktop/rune && cargo run
cd packages/apps/desktop/rune && cargo test
cd packages/apps/desktop/rune && cargo clippy --all-targets -- -D warnings
```

## Conventions

- Server discovery order is the same contract on every native platform:
  `$OPENSDECK_SERVER` → exe/bundle dir → `PATH` → walk up for
  `target/{release,debug}/open-deck-server`. Keep it identical.
- The server stdout banner (`Pairing token : …`, `Monitor : …`,
  `WebSocket URL`) is a contract — parse tolerantly, never require exact
  formatting.
- The QR payload `opendeck://connect?host=…&port=…&token=…` (plus optional
  `tls_port=` for secure mode) is a contract with the phone apps — keep it
  identical across platforms.
- `packages/apps/desktop/tauri` cannot spawn `open-deck-server`: do not add
  fake start/stop controls; `ServerView` emits a copyable launch command
  instead.
- `packages/apps/desktop/rune` also expects a running server. It supports
  `OPENDECK_HOST`, `OPENDECK_PORT`, `OPENDECK_TOKEN`, and the testing/launcher
  convenience `OPENDECK_AUTOCONNECT=1`.
- `packages/apps/desktop/tauri/src-tauri` pins `tauri =2.13.1` /
  `tauri-build =2.8.1` exact (same as `packages/apps/mobile/tauri`);
  `Cargo.lock` is committed. Desktop targets only — no
  `gen/apple`/`gen/android`.
- `packages/apps/desktop/rune` is intentionally excluded from the root Cargo
  workspace because Rune is pinned by git revision and the crate has its own
  committed `Cargo.lock`.
- Per-directory details live in each subdirectory's `AGENTS.md`/`README.md`.
