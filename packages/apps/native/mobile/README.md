# packages/apps/native/mobile/

Phone clients for OpenDeck — the "Stream Deck" side of the product. All apps
speak the same WebSocket protocol as `open-deck-server`
(`crates/open-deck-server/README.md`): live JPEG desktop frames in, JSON
mouse/keyboard messages out.

| Directory         | Platform | Stack                                      |
| ----------------- | -------- | ------------------------------------------ |
| `native/android/` | Android  | Kotlin, Jetpack Compose, OkHttp            |
| `native/ios/`     | iOS      | SwiftUI, URLSessionWebSocketTask, xcodegen |
| `tauri/`          | Any      | React + Vite (also the Tauri mobile shell) |

Pairing comes from the desktop companions' QR / `opendeck://connect` link. Links
may carry `tls_port=` — when present (or a **Secure connection** toggle is
enabled), apps connect over `wss://`/`https://` on the server's TLS port instead
of cleartext `ws://`/`http://`. Secure mode requires the OpenDeck self-signed CA
to be installed and trusted on the phone (one-time profile install from
`https://<pc>:<tls-port>/opendeck-cert.cer`).

The server also supports scoped tokens (`POST /auth/tokens`): a `view` token
streams the screen but cannot inject input or call the admin API — clients show
a view-only state when `hello.scope == "view"`.

See each subdirectory's README for build instructions.
