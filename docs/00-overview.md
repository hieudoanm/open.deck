# 00 — Overview

Product vision and scope for `open.deck`.

- **What it is:** a LAN remote-desktop companion — an old phone becomes a
  low-latency display + input device for a PC. A Rust/Axum server streams JPEG
  frames over WebSocket; clients send touch/keyboard/mouse input back.
- **Why it exists:** repurpose spare phones as secondary displays without cloud
  services, accounts, or subscriptions.
- **Surfaces:** `crates/open-deck-server/` (Rust + embedded web),
  `packages/apps/cross/tauri/mobile` (React+Vite, Tauri-wrapped for
  iOS/Android), `packages/apps/native/mobile/{ios,android}` native apps,
  `packages/apps/desktop/{native,web}` companions, `packages/landing`.
- **Scope boundary:** local-first — no cloud relay, telemetry, accounts, or
  remote API; pairing tokens are the only auth.
