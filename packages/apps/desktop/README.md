# packages/apps/desktop/

Desktop companions for OpenDeck. Each app locates (or bundles) the
`open-deck-server` binary from `crates/open-deck-server/`, launches it, and shows the pairing
token — usually as a QR code the phone app scans.

| Directory         | Platform          | Stack                                 |
| ----------------- | ----------------- | ------------------------------------- |
| `native/macos/`   | macOS 14+         | SwiftUI (SwiftPM + xcodegen)          |
| `native/linux/`   | Linux             | Rust + GTK4/libadwaita                |
| `native/windows/` | Windows           | WinUI 3 (.NET 8, unpackaged)          |
| `web/`            | Browser + desktop | React + Vite, optional Tauri v2 shell |

The actual streaming/input logic lives in `crates/open-deck-server/`; the native apps are
launchers + pairing UX. `web/` is the browser port of the same console —
it can't spawn the server, so it expects one already running (or is served
by it directly) — and `web/src-tauri/` wraps it as a desktop app
(`pnpm tauri:dev` / `pnpm tauri:build`). See each subdirectory's README for
build instructions.
