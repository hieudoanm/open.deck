# Mobile web app

`packages/apps/cross/tauri/mobile` is the browser dashboard for
`open-deck-server` — React + Vite + Tailwind/daisyUI, installable as a PWA. Its
production build is copied into `crates/open-deck-server/web/` and embedded into
the server binary, so a single `open-deck-server` download serves this UI at
`http://<host>:<port>/`. The same source is also wrapped as native Android and
iOS apps with Tauri (`src-tauri/`).

## What it does

- **Screen** — live JPEG stream of the host desktop with touch, mouse, keyboard
  and scroll injection, plus a bottom bar of common keys.
- **System** — host stats (CPU/memory/disk/network/battery) with per-widget
  detail views, listening ports with token-gated kill, top processes.
- **Clipboard** — view, set and clear the host clipboard history.
- **Controls** — host hardware toggles (wifi, sound, bluetooth, keyboard,
  brightness).
- **Widgets** — weather, crypto, forex, stocks, clocks, timers, world clock.
- **Bookmarks** — curated link grid; tiles call `POST /open?token=…` and open on
  the host desktop's default browser.
- **Pairing** — accepts `?host=&port=&token=` URL params (the server's startup
  QR encodes this), `opendeck://connect` and `ws(s)://` links, or manual entry.

## Run in a browser

```sh
cd packages/apps/cross/tauri/mobile
pnpm install
pnpm dev        # vite dev server; auto-connects with ?host=&port=&token= or VITE_* env vars
pnpm build      # outputs dist/
```

Dev auto-connect creds come from `?host=&port=&token=` URL params or the
`VITE_HOST` / `VITE_PORT` / `VITE_TOKEN` env vars (defaults `127.0.0.1:47821`,
empty token). Example:

```sh
open-deck-server --token dev &
VITE_TOKEN=dev pnpm dev
```

To embed the build in the server binary (or use `make web` from the repo root):

```sh
rm -rf ../../crates/open-deck-server/web && cp -r dist ../../crates/open-deck-server/web
```

## Tauri mobile builds

```sh
pnpm tauri:ios:dev       # local run on simulator/device (needs Xcode)
pnpm tauri:ios:build     # CI/release only (device builds need Apple signing)

pnpm tauri:android:init  # once locally, after installing Android SDK + NDK
pnpm tauri:android:dev   # local run on device/emulator
pnpm tauri:android:build # CI/release only
```

Android requires `ANDROID_HOME`/`NDK_HOME` or an SDK install with an NDK; the
iOS project is already generated under `src-tauri/gen/apple`. Prefer `*:dev`
locally; the heavy `*:build` commands are for CI/release. Prebuilt bundles are
attached to [GitHub releases](https://github.com/hieudoanm/open.deck/releases)
as `mobile-web-android-open-deck.apk` and
`mobile-web-ios-open-deck.xcarchive.zip`.
