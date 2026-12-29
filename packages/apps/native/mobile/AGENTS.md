# packages/apps/native/mobile/

Native phone/tablet clients for OpenDeck — they speak the same WebSocket
protocol as `open-deck-server` (`crates/open-deck-server/README.md`).

| Directory  | Platform | Stack                                                        |
| ---------- | -------- | ------------------------------------------------------------ |
| `android/` | Android  | Kotlin, Jetpack Compose, OkHttp WebSocket                    |
| `ios/`     | iOS      | SwiftUI, URLSessionWebSocketTask, xcodegen-generated project |

Per-directory details live in each subdirectory's `AGENTS.md`/`README.md`. The
shared React web client lives one level up in
`packages/apps/cross/tauri/mobile/`.
