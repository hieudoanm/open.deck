# Desktop web console

`packages/apps/cross/tauri/desktop` is the browser port of the native desktop
companions — a React + Vite + Tailwind/daisyUI console that talks to
`open-deck-server` over the same WebSocket + HTTP API. It can also be wrapped as
a native desktop app with Tauri (`src-tauri/`).

## What it does

- **Screen** — live JPEG stream of the host desktop with mouse, keyboard and
  scroll injection (the same protocol the phone apps use).
- **Overview** — server status (clients, monitor/stream resolution, fps, host
  CPU/memory/disk/network), connected devices with kick, and the actions runner
  (`GET /actions`, `POST /actions/run`).
- **Pairing** — QR code for the `opendeck://connect?host=…&port=…&token=…`
  payload the native companions render, plus copyable web/WebSocket URLs.
- **Server** — readout of the running server and a launch-command builder for
  `--port`/`--fps`/`--quality`/`--max-width`/`--token`.
- **Host tools** — system stats, listening ports (with kill), running apps,
  clipboard history, hardware controls, window workspaces.
- **Network & tools** — public IP, DNS lookup, bookmarks (opened on the host
  desktop), unit converter, weather/crypto/forex/stock widgets, clocks.

## Run in a browser

```sh
cd packages/apps/cross/tauri/desktop
pnpm install
pnpm dev        # http://localhost:5174
```

Open `http://localhost:5174/?host=<server-host>&port=47821&token=<token>` — or
just enter the details on the connect screen. The same `dist/` build can be
hosted on any static file server, or served by `open-deck-server` itself.

## Run as a desktop app (Tauri)

```sh
cd packages/apps/cross/tauri/desktop
pnpm tauri:dev    # dev shell with hot reload
pnpm tauri:build  # release bundles: .dmg/.msi/.exe/.deb/.AppImage/.rpm
```

Prebuilt unsigned bundles are attached to
[GitHub releases](https://github.com/hieudoanm/open.deck/releases) as
`desktop-web-<platform>-open-deck.*`.

## Browser vs. native companions

The GTK/SwiftUI/WinUI companions locate and spawn `open-deck-server` themselves
and scrape its stdout banner. A browser page cannot spawn local processes, so
this console expects an already-running server: connect with host/port/token (or
let the server serve the UI), and use the Server page's launch command when you
need to (re)start it with custom flags.
