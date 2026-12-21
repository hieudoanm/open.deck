# packages/apps/desktop/

Desktop companions and consoles for OpenDeck. The native companions locate
(or bundle) the `open-deck-server` binary from `crates/open-deck-server/`,
launch it, and show the pairing token — usually as a QR code the phone app
scans. The console variants connect to an already-running server over the
wire protocol.

| Directory         | Platform          | Stack                                     |
| ----------------- | ----------------- | ----------------------------------------- |
| `native/macos/`   | macOS 14+         | SwiftUI (SwiftPM + xcodegen)              |
| `native/linux/`   | Linux             | Rust + GTK4/libadwaita                    |
| `native/windows/` | Windows           | WinUI 3 (.NET 8, unpackaged)              |
| `tauri/`          | Browser + desktop | React 19 + Vite + Tauri v2 (`src-tauri/`) |
| `rune/`           | Native desktop    | Rust + Rune/rune-kit, no webview          |

The actual streaming/input logic lives in `crates/open-deck-server/`; the
native companions are launchers + pairing UX. `tauri/` is the React/Tauri
reference console — it cannot spawn the server, so it expects one already
running (or is served by it directly). `rune/` is the native Rust console
rebuilt from that reference with Linear-inspired styling. See each
subdirectory's README for build instructions.
