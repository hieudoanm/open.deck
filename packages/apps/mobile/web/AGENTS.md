# OpenDeck Web

Browser dashboard for `open-deck-server` — React 19 + Vite + TypeScript +
Tailwind CSS v4 + daisyUI 5. The production build (`dist/`) is copied to
`crates/open-deck-server/web/` and embedded into the server binary via `include_dir`, so a
single `open-deck-server` download serves this UI at `http://<host>:<port>/`.

## Commands

```bash
pnpm install
pnpm dev          # vite dev server (port 5173)
pnpm build        # tsc -b && vite build -> dist/
pnpm preview      # serve the production build locally
pnpm format       # prettier --write (tailwind class sorting enabled)
pnpm format:check
pnpm lint         # eslint --fix
pnpm lint:check   # eslint
make web          # from repo root: install + build + copy dist -> crates/open-deck-server/web
```

Tauri mobile builds live in `src-tauri/` (see README "Tauri mobile builds").
The iOS project is already generated under `src-tauri/gen/apple`; Android
requires an Android SDK + NDK, then `pnpm tauri:android:init` generates
`src-tauri/gen/android` and locks landscape orientation. Use `*:dev` locally;
`*:build` is CI/release only (`.github/workflows/ci.yaml` jobs
`mobile-web-android` / `mobile-web-ios`).

`predev` kills anything on port 5173 (`kill-port`); `prebuild` cleans `dist/`
(`rimraf`).

## Structure

- `index.html` — Vite entry; PWA metas (manifest, apple-touch-icon,
  `black-translucent`, `theme-color`), zoom disabled via viewport meta
- `src/main.tsx` / `src/App.tsx` — mount + connect ↔ deck session state;
  `?host=&port=&token=` URL params prefill and auto-connect (the server's
  startup QR encodes this URL)
- `src/pages/` — `ConnectPage` (daisyUI card/inputs) and `DeckPage`
  (top bar, swipe pager, dots, nav buttons, `POST /open`)
- `src/components/` — `StreamView` (first pager page: JPEG frames as
  `<img>` + mouse/keyboard/scroll injection — natives' deck page parity),
  `SystemView` (minimal stat widgets — CPU/mem/disk/net/battery/host —
  each tap opens a `DetailModal` with the full breakdown) +
  `PortsView`/`AppsView` (ports/apps lists;
  ports rows have token-gated Kill/Force → `POST /ports/kill`),
  `ClipboardView` (`GET/POST/DELETE /clipboard` desktop history),
  `IPView` (public IP + geo/org), `DnsView` (DNS lookup — own page),
  `NfcView ("not supported on
web" card → Android APK / iOS release links), `BookmarksView`,
`CalculatorView`, `ConverterView`, `ControlView` (`GET/POST /controls`
  host hardware toggles)
- `src/lib/` additions — `ip.ts` (ipify → ipinfo.io → ipapi.co chain +
  Google DoH `dnsLookup`, natives `IPService` parity), `pairing.ts`
  (`opendeck://connect` / https QR / `ws(s)://` link → creds parser for the
  ConnectPage "paste a pairing link" field — native deep-link parity)
- `src/widgets/` — `ControlView` (first pager page; `GET/POST /controls`
  host hardware toggles — wifi/sound/bluetooth/keyboard/brightness),
  `WidgetsPage` (Info page: `WeatherWidget` Open-Meteo, `CryptoWidget`
  CoinGecko keyless, `ForexWidget` open.er-api.com VND base, `StockWidget` —
  each shows top rows, tap opens `DetailModal` with the full list),
  `ClockPage` (widget grid: Date/Time card opens the watchface in a
  `DetailModal`, `PomodoroWidget` in a ¼-width full-height column,
  `CountdownWidget`, `TimerWidget`, `StopwatchWidget` — natives' Clock
  suite parity), `WorldClockPage`
  (zone grid, own pager page after Clock), `Widget` (shared card,
  optional `onClick`), `index.ts` barrel
- `src/hooks/` — `useWakeLock` (native Screen Wake Lock → hidden muted
  `wake.mp4` fallback for insecure http:// contexts), `useNow` (clock),
  `useLocalStorage` (widget settings)
- `src/lib/` — `format.ts` (`fmtBytes`/`fmtRate`/`fmtUptime`), `ui.ts`
  (shared Tailwind class strings), `weather.ts` (Open-Meteo + ClockCities
  port), `crypto.ts` (CoinGecko, keyless), `forex.ts` (open.er-api.com VND
  base), `stocks.ts`
- `src/data/bookmarks.ts` — generated bookmark list migrated from
  `omni/packages/web` `apps.csv` (Phosphor icons via `react-icons/pi`)
- `src/lib/format.ts` — `fmtBytes` / `fmtRate` / `fmtUptime`
- `src/types.ts` — WS/HTTP payload types mirroring `crates/open-deck-core/src/protocol.rs`
- `src/index.css` — Tailwind/daisyUI imports, custom `opendeck` theme,
  widget/pager/bookmark styles using `cqw`/`cqh` container units
- `public/` — `manifest.webmanifest`, `icons/`, `wake.mp4` (copied to dist root)
- `src-tauri/` — Tauri v2 wrapper (`tauri.conf.json`, Rust shell, icons,
  capabilities); `gen/apple` is committed, `gen/android` is created by
  `pnpm tauri:android:init`
- `scripts/tauri-android-orient.mjs` — sets `android:screenOrientation="landscape"`
  after `tauri android init`
- `.prettierignore` — ignores `dist/` and `src-tauri/gen/`

## Conventions

- After editing, run `make web` (or `pnpm build` + copy `dist/` to
  `crates/open-deck-server/web/`) — `crates/open-deck-server/web/` is committed build output; never edit it.
- Keep `pnpm-lock.yaml` committed; deps are pinned exact in `package.json`.
- `src-tauri/Cargo.toml` pins `tauri =2.13.0` / `tauri-build =2.8.0`; verify
  with `cargo check` and `cargo clippy --all-targets -- -D warnings` in
  `src-tauri` (Cargo.lock is committed).
- Keep `src-tauri/gen/apple/project.yml` and `opendeck-web_iOS/Info.plist`
  landscape-only. `src-tauri/gen/android` is generated locally by
  `pnpm tauri:android:init` (needs Android SDK/NDK); commit it after review.
- The pager pages are a fixed array in `DeckView` — new pages get dots,
  arrows, and swipe support automatically.
- Bookmark tiles call `POST /open?token=…` on the server (token-gated);
  links open on the **host desktop's** default browser. `src/data/bookmarks.ts`
  is the canonical bookmark list — `node scripts/gen-bookmarks.mjs` (repo
  root) regenerates the native copies (`BookmarksData.swift`/`.kt`).
- ESLint uses `eslint-plugin-react-hooks` — avoid synchronous `setState`
  inside effect bodies (`react-hooks/set-state-in-effect`).
