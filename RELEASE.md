## OpenDeck — latest build

OpenDeck turns an old phone or a browser tab into a "Stream Deck"-style
companion for your PC: a Rust server streams the desktop over WebSocket and
injects touch/keyboard input back into the session. Every client below talks
to the same `open-deck-server` — pick whichever fits.

### Downloads

All files are attached to this release. Grab the ones you need:

#### Server — `open-deck-server`

The companion process that captures the screen and brokers client
connections. Embed-free single binaries; the web UI is compiled in.

| Platform            | Asset                                                                                                                                                      |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux x86_64        | [server-open-deck-x86_64-unknown-linux-gnu](https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-x86_64-unknown-linux-gnu)     |
| macOS Apple Silicon | [server-open-deck-aarch64-apple-darwin](https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-aarch64-apple-darwin)             |
| macOS Intel         | [server-open-deck-x86_64-apple-darwin](https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-x86_64-apple-darwin)               |
| Windows x86_64      | [server-open-deck-x86_64-pc-windows-msvc.exe](https://github.com/hieudoanm/open.deck/releases/latest/download/server-open-deck-x86_64-pc-windows-msvc.exe) |

#### Native desktop companions

Standalone GUI front-ends that find (or spawn) the server for you —
pairing QR, status, and remote control without a phone.

| Platform | Asset                                                                                                                                        | Notes                                     |
| -------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- |
| Linux    | [desktop-native-linux-open-deck](https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-native-linux-open-deck)             | GTK4/libadwaita binary (`chmod +x` first) |
| macOS    | [desktop-native-macos-open-deck.dmg](https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-native-macos-open-deck.dmg)     | Drag `OpenDeckMac.app` to Applications    |
| Windows  | [desktop-native-windows-open-deck.exe](https://github.com/hieudoanm/open.deck/releases/latest/download/desktop-native-windows-open-deck.exe) | WinUI 3, x64                              |

#### Mobile — native clients

| Platform | Asset                                                                                                                                      | Notes                                                           |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------- |
| Android  | [mobile-native-android-open-deck.apk](https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-native-android-open-deck.apk) | Debug build — enable "install unknown apps" to sideload         |
| iOS      | [mobile-native-ios-open-deck.app.zip](https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-native-ios-open-deck.app.zip) | Unsigned simulator build — open in Xcode and run on a simulator |

#### Mobile — Tauri web clients

Same UI as `mobile/web`, wrapped as installable apps.

| Platform | Asset                                                                                                                                            | Notes                                                 |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------- |
| Android  | [mobile-web-android-open-deck.apk](https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-web-android-open-deck.apk)             | Tauri shell around the web dashboard                  |
| iOS      | [mobile-web-ios-open-deck.xcarchive.zip](https://github.com/hieudoanm/open.deck/releases/latest/download/mobile-web-ios-open-deck.xcarchive.zip) | Unsigned xcarchive — open in Xcode to sign and deploy |

#### Desktop web console

`desktop/web` — the browser port of the desktop companions — is built per
platform in CI but shipped as workflow artifacts rather than release assets
(it's a static `dist/` you can host anywhere). Latest builds:
[CI artifacts](https://github.com/hieudoanm/open.deck/actions/workflows/ci.yaml)
(`desktop-web-linux`, `desktop-web-windows`, `desktop-web-macos-silicon`,
`desktop-web-macos-intel`).

### Quick start

```sh
open-deck-server --port 47821
```

Useful flags: `--bind`, `--fps`, `--quality`, `--max-width`,
`--token`/`OPENSDECK_TOKEN`, `--tui`, `--tls-port`. TLS is always on for the
web UI; the self-signed cert is served at `/opendeck-cert.cer`.

The server prints a random 24-character pairing token (or use
`--token`/`OPENSDECK_TOKEN`) plus the WebSocket URL:

```text
ws://<this-pc>:47821/ws?token=<token>
```

Pair any client with the LAN address and token — or paste the QR/`opendeck://`
link the desktop apps and server UI show.

### What's inside

- **Server** (`server/`) — Rust + Axum: screen capture (xcap → JPEG),
  WebSocket fan-out, input injection (enigo), clipboard history, host
  controls (wifi/sound/brightness/keyboard layout), ports/apps/process
  management, workspaces (save/restore window layouts), TLS, optional TUI.
- **Web dashboard** (`mobile/web/`, embedded in the server binary) — React +
  Vite: stream view, system stats, clock suite, world clock, calculator,
  converter, bookmarks, DNS/IP tools, NFC (Android), workspaces.
- **Desktop web console** (`desktop/web/`) — same surface as a desktop web app.
- **Native companions** — `desktop/linux` (GTK4), `desktop/macos` (SwiftUI),
  `desktop/windows` (WinUI 3), `mobile/ios` (SwiftUI), `mobile/android`
  (Kotlin/Compose).
- **Tauri wrappers** — `mobile/web/src-tauri` produces the installable
  Android/iOS builds above.

### Documentation

- [README](https://github.com/hieudoanm/open.deck#readme)
- [Protocol spec](https://github.com/hieudoanm/open.deck/blob/master/docs/PROTOCOL.md)
- [Contributing](https://github.com/hieudoanm/open.deck/blob/master/CONTRIBUTING.md)
- [Landing site & docs](https://hieudoanm.github.io/open.deck/docs/)
