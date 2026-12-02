# OpenDeck Web

Browser dashboard for `open-deck-server` — React + Vite + Tailwind CSS +
daisyUI. Zero runtime dependencies of its own; the production build is
copied into `crates/open-deck-server/web/` and embedded into the server binary, so a single
`open-deck-server` download serves this UI at `http://<host>:<port>/`.

## Develop

```sh
pnpm install
pnpm dev        # vite dev server — skips the connect form and auto-connects
pnpm build      # outputs dist/
```

Dev auto-connect creds come from `?host=&port=&token=` URL params or the
`VITE_HOST` / `VITE_PORT` / `VITE_TOKEN` env vars (defaults
`127.0.0.1:47821`, empty token). Example:

```sh
open-deck-server --token dev &
VITE_TOKEN=dev pnpm dev
```

## Tauri mobile builds

`src-tauri/` wraps this Vite build as a native app (`frontendDist: ../dist`).
The browser UI also calls `initLandscapeLock()` (`src/lib/orientation.ts`) to
request landscape orientation and show a rotate prompt when a browser cannot
honor the lock.

```sh
pnpm tauri:ios:dev       # local run on simulator/device (needs Xcode)
pnpm tauri:ios:build     # CI/release only (device builds need Apple signing)

pnpm tauri:android:init  # once locally, after installing Android SDK + NDK
pnpm tauri:android:dev   # local run on device/emulator
pnpm tauri:android:build # CI/release only
```

`pnpm tauri:android:init` generates `src-tauri/gen/android` and then runs
`scripts/tauri-android-orient.mjs` to set `android:screenOrientation="landscape"`
in the manifest. iOS is landscape-only via `src-tauri/gen/apple/project.yml`
and `opendeck-web_iOS/Info.plist`. Prefer `dev` locally; the heavy `*:build`
commands are for CI/release (`.github/workflows/ci.yaml` jobs
`mobile-web-android` and `mobile-web-ios`). Android builds require
`ANDROID_HOME`/`NDK_HOME` or an SDK install with an NDK; this repo does not
vendor the Android SDK.

Copy the build into the server (or use `make web` from the repo root):

```sh
rm -rf ../../../../crates/open-deck-server/web && cp -r dist ../../../../crates/open-deck-server/web
```

## Features

- Connect form (host/port/pairing token); `?host=&port=&token=` URL params
  prefill and auto-connect — the server's startup QR encodes this URL
- Three swipeable widget pages: system stats (WS `stats` feed), listening
  ports (`GET /ports`), top processes (`GET /apps`)
- Screen wake lock with a muted-video fallback for insecure (http://) contexts
- Installable PWA (manifest + icons in `public/`)
