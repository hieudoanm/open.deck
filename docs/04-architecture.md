# 04 — Architecture

See `server/README.md` for the wire protocol and `server/AGENTS.md` for
conventions.

## Components

```
┌─ server/ (Rust, Axum) ──────────────────────────────┐
│ xcap capture → JPEG frames ─┐                      │
│ enigo input injection ◄─────┤ WS /ws?token=<token> │
│ embedded web UI (include_dir)                      │
└──────────────────────────────┼──────────────────────┘
        ws://host:port/ws?token=… (LAN only)
        ┌──────────┬──────────┬──────────┐
   mobile/web   mobile/ios  mobile/android  desktop/* (companions)
   (React+Vite, Tauri-wrapped for mobile; native SwiftUI/Kotlin)
```

## Key decisions

- **Single WebSocket:** JPEG binary frames for video, JSON text frames
  for control — one connection carries both directions.
- **Token pairing:** random token (or `OPENSDECK_TOKEN`); pairing links
  may add `tls_port=` for secure mode.
- **Embedded web UI:** `mobile/web` builds to `server/web/` via `make
web`; `include_dir` embeds it — the server binary serves the client.
- **No cloud:** direct LAN WS; nothing leaves the network.
- **Protocol mirrored:** `server/README.md` spec ↔ `server/src/
protocol.rs` — update together.
