# AGENTS.md — packages/apps/cross/tauri

Tauri desktop and mobile shells for OpenDeck, split by platform:

- `desktop/` — the desktop app (Tauri 2 + web frontend). See `desktop/AGENTS.md`
  — it owns the detailed commands and conventions.
- `mobile/` — the mobile shell (Android/iOS targets).

The shells are thin: product behaviour lives in the shared frontend and core
logic, never in the Tauri glue. Keep platform-specific code inside the
respective platform directory.
