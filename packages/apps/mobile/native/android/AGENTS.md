# AGENTS.md — packages/apps/mobile/native/android

OpenDeck Android client: Kotlin + Jetpack Compose (Material 3), OkHttp
WebSocket, coroutines. Single-module Gradle project (`:app`), no version
catalog — dependency versions live in `app/build.gradle.kts`.

## Commands

```bash
cd packages/apps/mobile/native/android
./gradlew assembleDebug        # debug APK
./gradlew installDebug         # build + install on device
./gradlew lint testDebugUnitTest
./gradlew clean
```

Requires JDK 17+ and the Android SDK (`compileSdk = 35`, `minSdk = 26`).

## Structure

- `app/src/main/java/com/opendeck/app/DeckClient.kt` — WebSocket layer
  (OkHttp `WebSocketListener`). Binary frames → `Bitmap`; text frames parsed
  with `org.json`. Exposes `connect(url)`, `disconnect()`, `send(json)`,
  `sendMouseMove`, `sendMouseButton`, `sendKey`, and an `onStats` callback
  for server `{"type":"stats"}` host-metrics frames (~2s cadence).
- `DeckViewModel.kt` — `AndroidViewModel` owning form state (`host`,
  `port`, `token`), `ConnState`, latest `ImageBitmap` frame, `HelloInfo`,
  `desktopStats`, `page` (`DeckPage`), `focusMode`, NFC UI state
  (`nfcInfo`, `nfcBusy`, `writeText`/`writeUri`, `pendingWrite`), and
  the `nfcHistory`/`settings` stores; publishes
  `SessionState.deckConnected` for the accessibility service.
  `onTagScanned` records every read to `nfcHistory` and auto-opens the
  first http(s) URI record when `settings.autoOpenUrl` is on.
- `MainActivity.kt` — `HorizontalPager` over `DeckPage` (deck/control/clock/
  worldClock/system/ip/dns/ports/apps/workspaces/clipboard/nfc/bookmarks/calc/
  converter/widgets) with tappable dots — parity with iOS `DeckPagerView`;
  plus input mapping:
  `mapToDesktop()` converts view coords → stream coords → absolute desktop
  pixels (must match `ContentScale.Fit` letterboxing); `keyNameFor()` maps
  Android `KeyEvent`s to protocol key names; `handleDeepLink()` routes
  `opendeck://connect?host=…&port=…&token=…` intents (the desktop QR payload,
  registered in the manifest for both `VIEW` and `NDEF_DISCOVERED` so an NFC
  tag holding the URI also pairs) to `DeckViewModel.applyDeepLink`.
  `NfcDispatcher` is enabled in `onResume`/`onPause`; tag intents go to
  `DeckViewModel.onTagScanned`. `onStop` disconnects an active session.
- `Clock.kt`, `ClockViewModels.kt`, `ClockScreens.kt` — Clock suite ported
  from omni macOS (timer, stopwatch, pomodoro, countdown + Open-Meteo
  weather); coroutine-based VMs, parity with iOS `Clock/`. `ClockScreen`
  is a widget grid — the Time card opens the watchface in a dialog and the
  Pomodoro widget takes a ¼-width full-height column.
  `WorldClockScreen` is its own pager page (`DeckPage.WORLD_CLOCK`) —
  `WorldClockViewModel` + `WorldClockContent` in `ClockScreens.kt`.
- `SystemMonitor.kt`, `SystemScreen.kt` — phone-local stats (memory/CPU/
  battery/disk/network via `/proc`, `ActivityManager`, `BatteryManager`)
  plus desktop stats cards rendered from `desktopStats` behind a
  Phone/Desktop toggle — including host battery, memory pressure, and
  per-interface net rates (parity with iOS `System/`). Minimal stat
  widgets; tapping one opens a per-widget detail dialog with the full
  breakdown.
- `IPScreen.kt`, `DNSScreen.kt`, `IPService.kt` — IP info page (public IP)
  and DNS lookup page; parity with iOS `IP/` + `DnsView`.
- `HostApi.kt`, `PortsScreen.kt`, `AppsScreen.kt`, `ControlsScreen.kt` —
  host-introspection pages hitting the server's `GET /ports` (5s poll),
  `POST /ports/kill` (Kill/Force-kill dialog), `GET /apps` (2s poll),
  `GET/POST /controls` hardware toggles, token-gated `/clipboard` and `/open`
  endpoints; parity with iOS `Host/` and omni's Ports/Apps views. `HostApi`
  takes the pairing `token` as a third arg.
- `BookmarksData.kt`, `BookmarksScreen.kt` — bookmark grid → `POST /open` on
  the host desktop; data generated from `packages/apps/mobile/tauri/src/data/bookmarks.ts` by
  `scripts/gen-bookmarks.mjs` (do not edit).
- `Expr.kt`, `Convert.kt`, `CalculatorScreen.kt`, `ConverterScreen.kt` —
  calculator + unit converter (web `CalculatorView`/`ConverterView` parity);
  `Expr` is a recursive-descent evaluator, `Convert` holds the category/rate
  tables, and `DeckViewModel.expression` is shared between both screens.
- `MarketData.kt`, `WidgetsScreen.kt` — Info page (web `src/widgets/`
  Countdown/Crypto/Forex/Stock parity): CoinGecko, open.er-api.com VND base,
  and CNBC quote fetchers with the same cache windows as web; countdown
  persists in SharedPreferences `opendeck_widgets`/`countdown`.
- `ClipboardScreen.kt` — clipboard history viewer (`ClipboardManager`)
  with a Phone/Desktop toggle; desktop mode polls `GET /clipboard` and
  writes back via `POST /clipboard`; parity with iOS `Clipboard/`.
- `Nfc.kt` — NFC toolkit (ported from omni, no DI): `NfcTags.inspect/write`
  for NDEF read/write with URI/text/MIME record decoding (record strings
  are prefixed `URI: `/`Text: ` — strip `URI: ` before scheme checks),
  `NfcTagInfo.uid` from `tag.id`, and `NfcDispatcher` wrapping
  `enableForegroundDispatch`.
- `NfcHistory.kt` — `TagHistoryStore` (JSON file `filesDir/nfc-history.json`,
  500-entry cap — iOS `TagHistoryStore` parity) and `SettingsStore`
  (SharedPreferences `opendeck_settings`: `auto_open_url`, `dark_mode`,
  same keys/defaults as iOS `SettingsStore`).
- `MainActivity.kt` — `NfcScreen` has History/Settings dialogs
  (`NfcHistoryDialog`/`NfcSettingsDialog`) mirroring iOS `HistoryView`/
  `SettingsView` sheets; `dark_mode` switches `MaterialTheme` between
  `darkColorScheme()`/`lightColorScheme()`.
- `Focus.kt` / `OpenDeckAccessibilityService.kt` — session focus mode:
  while connected and enabled, leaving OpenDeck brings it back via
  `TYPE_WINDOW_STATE_CHANGED` events. `FocusMode` persists the setting;
  the service reads SharedPreferences directly (no IPC).

## Conventions

- The wire protocol is the contract — `crates/open-deck-server/README.md` at repo root and
  `crates/open-deck-core/src/protocol.rs` are normative. JSON is built by hand with
  `JSONObject.quote` for key strings; keep message shapes in sync with the
  server.
- `mouse_move` takes **absolute desktop pixels**, not normalized coords —
  always scale through the `hello` frame's `desktop_*`/`stream_*` fields.
- Compose-only UI, Material 3 color scheme (dark default; `dark_mode`
  setting selects dark/light), no XML layouts.
- `ClipboardMonitor` persists history to `filesDir/clipboard.json` and
  exposes pin/delete/clearUnpinned — parity with iOS `ClipboardStore`.
- `usesCleartextTraffic="true"` is required for `ws://`; do not add remote
  endpoints or weaken the pairing-token flow.
- Secure mode (`vm.secure` / `tls_port` pairing param) switches to
  `wss://`+`https://` on the server's TLS port. `network_security_config.xml`
  trusts user-installed CAs so the OpenDeck self-signed cert profile works —
  keep `<certificates src="user"/>` there.
- Treat tokens as secrets — never log them.
