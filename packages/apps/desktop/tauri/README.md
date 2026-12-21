# OpenDeck Desktop Web

Browser companion console for `open-deck-server` — the web port of the
native desktop companions (`packages/apps/desktop/native/linux` GTK4, `packages/apps/desktop/native/macos` SwiftUI,
`packages/apps/desktop/native/windows` WinUI 3). React 19 + Vite + TypeScript + Tailwind CSS v4

- daisyUI 5, same stack as `packages/apps/mobile/tauri`.

## What it does

- **Connect** — host/port/pairing-token form with paste-a-pairing-link
  support (`opendeck://connect`, `https://` QR URL, `ws(s)://`), same as
  the mobile app. `?host=&port=&token=` URL params prefill and
  auto-connect.
- **Screen** — live JPEG stream with mouse/keyboard/scroll injection
  (absolute desktop-pixel coordinates scaled from stream space).
- **Overview** — server status cards (clients, monitor/stream resolution,
  fps, host CPU/mem/disk/net/uptime), connected devices with kick
  (`GET /devices`, `POST /devices/{id}/disconnect`), and the actions
  runner (`GET /actions`, `POST /actions/run`).
- **Pairing** — QR code for the `opendeck://connect?host=…&port=…&token=…`
  payload the native companions render; LAN host resolved via
  `GET /net/ip` interfaces (en*/eth*/wlan* preferred). Also shows the web
  console URL, WebSocket URL, and token with copy buttons.
- **Server** — running-server readout (`/status` + WS `hello`) and a
  launch-command builder mirroring the natives' settings (port, fps,
  quality, max-width, token).
- **Host tools** — System stats, Ports (kill), Apps, Clipboard history,
  Controls (wifi/sound/bluetooth/keyboard/brightness), Workspaces.
- **Network** — public IP info and DNS lookup.
- **Tools** — Bookmarks (open on the host desktop via `POST /open`),
  Calculator, Converter, Widgets (weather/crypto/forex/stocks), Clock,
  World Clock.

## Browser limitation vs. the native companions

The GTK/SwiftUI/WinUI apps locate and spawn `open-deck-server` themselves
(`ServerLocator`/`locate_server`/`FindServerBinary`), scrape its stdout
banner for the pairing token, and poll `/status`. A browser page cannot
spawn local processes or read server stdout, so this console:

- expects an already-running server (entered on the connect screen, or
  implicit when the UI is served by the server itself), and
- ports the _settings_ surface as a copyable `open-deck-server …` launch
  command rather than live start/stop controls.

When built output is served by `open-deck-server` (the `crates/open-deck-server/web`
embed), the "Server" view detects embedded mode automatically.

## Commands

```bash
pnpm install
pnpm dev          # vite dev server (port 5174)
pnpm build        # tsc -b && vite build -> dist/
pnpm preview      # serve the production build locally
pnpm tauri:dev    # Tauri desktop shell (macOS/Linux/Windows)
pnpm tauri:build  # release bundles (.app/.deb/.msi/…)
pnpm format       # prettier --write
pnpm lint:check   # eslint
```

## Tauri desktop shell

`src-tauri/` wraps the Vite build in a Tauri v2 desktop app
(`io.github.hieudoanm.open.deck`, window 1280×800 min 960×600) — the same
`tauri =2.13.1` / `tauri-build =2.8.1` pins as `packages/apps/mobile/tauri`. It targets
desktop platforms only (no `gen/apple`/`gen/android`); run
`pnpm tauri:dev`/`pnpm tauri:build` from this directory. `Cargo.lock` is
committed; `cargo check`/`clippy` apply inside `src-tauri/`.

The shell loads `dist/` (or `localhost:5174` in dev) — all server
communication stays plain `fetch`/WebSocket to the host:port entered on
the connect screen, so the app works against any reachable
`open-deck-server`.

Deployed standalone (any static host), behind the same-origin server, or
as a native desktop bundle via Tauri. Not wired into `make web` — that
target embeds `packages/apps/mobile/tauri` into the server binary; this is an
alternative console.
