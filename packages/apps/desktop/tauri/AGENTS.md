# AGENTS.md — packages/apps/desktop/tauri

OpenDeck desktop web console: React 19 + Vite + TypeScript + Tailwind CSS
v4 + daisyUI 5. Browser port of the native desktop companions
(`packages/apps/desktop/native/linux`, `packages/apps/desktop/native/macos`, `packages/apps/desktop/native/windows`) — server status,
pairing QR, launch settings, and the full remote-desktop/admin surface —
talking to `open-deck-server` over the protocol in `crates/open-deck-server/README.md`.

## Commands

```bash
pnpm install
pnpm dev          # vite dev server (port 5174, strict)
pnpm build        # tsc -b && vite build -> dist/
pnpm preview      # serve the production build locally
pnpm tauri:dev    # Tauri v2 desktop shell (src-tauri/)
pnpm tauri:build  # release bundles
pnpm format       # prettier --write (tailwind class sorting enabled)
pnpm format:check
pnpm lint         # eslint --fix
pnpm lint:check   # eslint
```

`src-tauri/` verification: `cd src-tauri && cargo check` /
`cargo clippy --all-targets -- -D warnings`. `Cargo.lock` is committed;
`tauri =2.13.1` / `tauri-build =2.8.1` are pinned exact (same as
`packages/apps/mobile/tauri`). Desktop targets only — no `gen/apple`/`gen/android`.

## Structure

- `index.html` — Vite entry; PWA metas, `opendeck` daisyUI theme.
- `src/App.tsx` — connect ↔ console state; `?host=&port=&token=` URL
  params prefill and auto-connect (same contract as `packages/apps/mobile/tauri`).
- `src/pages/ConnectPage.tsx` — host/port/token + pairing-link paste.
- `src/pages/ConsolePage.tsx` — desktop shell: left sidebar nav (Session /
  Host / Network / Tools groups), status bar, WS + `/status` `/ports`
  `/apps` polling. View switching is local state — no router dep.
- `src/components/` — `StreamView` (JPEG frames + input injection),
  `OverviewView` (status cards + `/devices` + `/actions`),
  `PairingView` (QR + connection details), `ServerView` (running-server
  readout + launch-command builder), plus the shared admin views ported
  from `packages/apps/mobile/tauri` (`SystemView`, `PortsView`, `AppsView`,
  `ClipboardView`, `ControlView`, `WorkspacesView`, `IPView`, `DnsView`,
  `BookmarksView`, `CalculatorView`, `ConverterView`, `DetailModal`).
- `src/widgets/` — info/clock widgets shared with `packages/apps/mobile/tauri`.
- `src/lib/` — `qr.ts` (`qrcode` → data URL), `pairing.ts` (pairing-link
  parser), `format.ts`, `ui.ts`, plus mobile-shared fetch helpers.
- `src-tauri/` — Tauri v2 shell (`tauri.conf.json`, Rust lib/bin,
  capabilities, icons copied from `packages/apps/mobile/tauri`); `devUrl` is
  `localhost:5174`, `frontendDist` is `../dist`.
- `src/data/bookmarks.ts` — canonical bookmark list (same file as
  `packages/apps/mobile/tauri`; `node scripts/gen-bookmarks.mjs` regenerates natives).

## Conventions

- Wire protocol is `crates/open-deck-server/README.md`; `crates/open-deck-core/src/protocol.rs` mirrors
  it — update both together. Client → server is JSON text frames; server
  → client is JSON text + binary JPEG frames.
- All API endpoints need the pairing token (`?token=` or
  `X-OpenDeck-Token`); never commit real tokens.
- The QR payload `opendeck://connect?host=…&port=…&token=…` is a contract
  with the native companions — keep it identical.
- Browsers cannot spawn `open-deck-server` — do not add fake
  start/stop controls; `ServerView` emits a copyable launch command.
- `react-hooks/set-state-in-effect`: defer initial effect loads with
  `setTimeout(fn, 0)` (see `ControlView`, `OverviewView`).
- ESLint + Prettier (tailwind class sorting) apply; run `pnpm lint:check`
  and `pnpm build` before committing.
- `dist/` is build output — do not commit it (gitignored via workspace
  `!packages/**/dist` pattern; add `packages/apps/desktop/tauri/dist` to `.gitignore` if
  needed).
