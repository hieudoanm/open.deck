# packages/apps/desktop/native/

Native desktop companions for OpenDeck — one app per OS, each locating (or
bundling) the `open-deck-server` binary, launching it, and showing the
pairing token (usually as a QR code the phone app scans).

| Directory  | Platform | Stack                      |
| ---------- | -------- | -------------------------- |
| `macos/`   | macOS    | SwiftUI (SwiftPM/xcodegen) |
| `linux/`   | Linux    | Rust + GTK4/libadwaita     |
| `windows/` | Windows  | WinUI 3 (.NET 8)           |

Per-directory details live in each subdirectory's `AGENTS.md`/`README.md`.
Build/test commands are listed in `packages/apps/desktop/AGENTS.md` and the
root `AGENTS.md`.
