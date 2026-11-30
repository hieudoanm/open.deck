# desktop/

Desktop companions for OpenDeck. Each native app locates (or bundles) the
`open-deck-server` binary from `server/`, launches it, and shows the pairing
token — usually as a QR code the phone app scans. `web/` is the browser/Tauri
console variant that cannot spawn processes and expects a running server.
The normative wire protocol lives in `server/README.md` (Protocol section),
mirrored by `server/src/protocol.rs`.

## Subdirectories

| Directory  | Platform          | Stack                                     |
| ---------- | ----------------- | ----------------------------------------- |
| `macos/`   | macOS 14+         | SwiftUI (SwiftPM + xcodegen)              |
| `linux/`   | Linux             | Rust + GTK4/libadwaita                    |
| `windows/` | Windows           | WinUI 3 (.NET 8, unpackaged)              |
| `web/`     | Browser + desktop | React 19 + Vite + Tauri v2 (`src-tauri/`) |

The actual streaming/input logic lives in `server/`; the native apps are
launchers + pairing UX. `web/` reuses the `mobile/web` component library and
talks to any reachable server over the wire protocol

## Commands

```bash
# macOS
cd desktop/macos && swift build        # or: xcodegen generate && open OpenDeckMac.xcodeproj

# Linux (needs GTK4/libadwaita dev packages)
cd desktop/linux && cargo build --release

# Windows
cd desktop/windows && dotnet build OpenDeckWinUI.sln -c Release

# Web console + Tauri shell
cd desktop/web && pnpm install && pnpm dev        # vite dev, port 5174
cd desktop/web && pnpm tauri:dev                  # Tauri desktop shell
cd desktop/web/src-tauri && cargo check           # Rust shell checks
```

## Conventions

- Server discovery order is the same contract on every native platform:
  `$OPENSDECK_SERVER` → exe/bundle dir → `PATH` → walk up for
  `server/target/{release,debug}/open-deck-server`. Keep it identical.
- The server stdout banner (`Pairing token : …`, `Monitor : …`,
  `WebSocket URL`) is a contract — parse tolerantly, never require exact
  formatting.
- The QR payload `opendeck://connect?host=…&port=…&token=…` (plus optional
  `tls_port=` for secure mode) is a contract with the phone apps — keep it
  identical across platforms.
- `desktop/web` cannot spawn `open-deck-server`: do not add fake start/stop
  controls; `ServerView` emits a copyable launch command instead.
- `desktop/web/src-tauri` pins `tauri =2.13.0` / `tauri-build =2.8.0` exact
  (same as `mobile/web`); `Cargo.lock` is committed. Desktop targets only —
  no `gen/apple`/`gen/android`.
- Per-directory details live in each subdirectory's `AGENTS.md`/`README.md`.
