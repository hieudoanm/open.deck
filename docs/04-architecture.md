# 04 — Architecture

See `crates/open-deck-server/README.md` for the wire protocol and `crates/open-deck-server/AGENTS.md` for
conventions.

## Components

```
┌─ crates/open-deck-server/ (Rust, Axum) ──────────────────────────────┐
│ xcap capture → JPEG frames ─┐                      │
│ enigo input injection ◄─────┤ WS /ws?token=<token> │
│ embedded web UI (include_dir)                      │
└──────────────────────────────┼──────────────────────┘
        ws://host:port/ws?token=… (LAN only)
        ┌──────────┬──────────┬──────────┐
   packages/apps/mobile/web   packages/apps/mobile/ios  packages/apps/mobile/android  packages/apps/desktop/* (companions)
   (React+Vite, Tauri-wrapped for mobile; native SwiftUI/Kotlin)
```

## Key decisions

- **Single WebSocket:** JPEG binary frames for video, JSON text frames
  for control — one connection carries both directions.
- **Token pairing:** random token (or `OPENSDECK_TOKEN`); pairing links
  may add `tls_port=` for secure mode.
- **Embedded web UI:** `packages/apps/mobile/web` builds to `crates/open-deck-server/web/` via `make
web`; `include_dir` embeds it — the server binary serves the client.
- **No cloud:** direct LAN WS; nothing leaves the network.
- **Protocol mirrored:** `crates/open-deck-server/README.md` spec ↔ `crates/open-deck-core/src/
protocol.rs` — update together.
