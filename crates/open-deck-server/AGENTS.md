# crates/open-deck-server

`open-deck-server` — the Rust companion process that captures the primary
monitor and streams JPEG frames to OpenDeck clients over WebSocket, while
injecting their mouse/keyboard/text input back into the OS.

## Commands

```bash
cargo run --release -p open-deck-server -- --port 47821 --fps 15 --quality 70
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace   # all from repo root
```

Useful flags: `--bind`, `--port` (default `47821`), `--fps`, `--quality`,
`--max-width`, `--token` (or `OPENSDECK_TOKEN`; empty is rejected, <16 chars
warns), `--tui` (interactive terminal UI; replaces the startup banner),
`--tls-port` (HTTPS port, default `--port + 1`; TLS is always on — self-signed
cert persisted in the user data dir (0700), served at `/opendeck-cert.cer`,
needed for iOS Screen Wake Lock), `--tls-only` (no plaintext ws:// listener —
clients must use wss). The startup banner prints the pairing token, WebSocket
URL, path, and monitor size — desktop companion apps parse it, so keep the
format stable.

HTTP endpoints: `GET /` and any other unmatched path serve the embedded web UI —
the Vite build output in `crates/open-deck-server/web/` (source:
`packages/apps/cross/tauri/mobile/`, built via `make web`). **Every API endpoint
requires the pairing token** — `?token=<t>` query param or `X-OpenDeck-Token`
header — enforced by the `auth_gate` middleware in `src/main.rs` — constant-time
compare + per-IP throttle (`AuthGate`, 10 failures/60s → 429) lives in
`open-deck-core`'s `auth` module. Only `/health`, `/opendeck-cert.cer` and the
static web UI are public. Endpoints: `GET /status` (JSON client count +
packages/apps/desktop/stream info), `GET /ports` + `POST /ports/kill`
(SIGTERM/SIGKILL) + `GET /ports/check|find|scan` +
`GET /net/ip|dns|ping|whois|http|status` + `GET /system/env|path|disk`
(host/network diagnostics ported from the omni CLI `net`/`port`/`system` modules
— see `src/netinfo.rs`), `GET /apps` (host introspection — listening sockets via
`lsof`/`netstat`, processes via `sysinfo`; both spawn-blocking),
`GET|POST|DELETE /clipboard` (desktop clipboard history + write-back),
`GET|POST /controls` (host hardware toggles:
wifi/sound/bluetooth/keyboard-layout/brightness — platform probes, macOS uses a
compiled Swift helper), `GET|POST|DELETE /workspaces` +
`POST /workspaces/{id}/restore` (window-layout save/restore), `GET /devices` +
`POST /devices/{id}/disconnect`, and `GET /ws?token=…` for the WebSocket
upgrade.

## Structure

- `src/main.rs` — CLI args (`clap`), Axum router, per-client socket tasks,
  broadcast frame fan-out, client counter.
- `src/tui.rs` — opt-in `--tui` terminal UI (ratatui/crossterm): overview,
  devices, actions, and logs; quitting exits the process because the capture
  blocking task has no shutdown path.
- `src/capture.rs` — monitor enumeration + frame capture (`xcap`) and JPEG
  encoding (`image`); emits `protocol::Frame` on a `tokio::broadcast` channel.
- `src/stats.rs` — host metrics sampler (`sysinfo`, ~2s cadence) broadcast as
  `ServerMessage::Stats`; each client socket forwards the latest snapshot so
  mobile System pages can show desktop stats.
- `src/hostinfo.rs` — `GET /ports` + `GET /apps` collectors: lsof on unix /
  netstat on Windows for listening sockets (pid + process name), sysinfo for the
  process list (cpu/mem), plus `/system/env|path|disk` helpers. Blocking —
  handlers use `spawn_blocking`.
- `src/netinfo.rs` — `/net/*` + `/ports/check|find|scan` diagnostics ported from
  omni CLI: public IP geo (ipify→ipinfo→ipapi), hand-rolled UDP/53 DNS
  (A/AAAA/CNAME/MX/NS/TXT), TCP ping, whois, HTTP fetch (ureq), statuspage
  probes, port scan. All blocking — handlers use `spawn_blocking`.
- `src/input.rs` — dedicated OS input thread (`enigo`) consuming
  `ClientMessage`s for mouse, scroll, key, and text injection.
- `src/stats.rs` — 2s `sysinfo` sampler → `ServerMessage::Stats` broadcast;
  battery (`pmset`/sysfs), memory pressure (`kern.memorystatus_level`/
  `/proc/pressure/memory`), and per-interface net rates are platform probes.
- `src/hostinfo.rs` — `GET /ports` (lsof/netstat) + `GET /apps` (sysinfo) +
  `kill_process` (omni `SignalProcessTerminator` parity).
- `src/clipboard.rs` — 2s clipboard poller (`pbpaste`/`xclip`/`powershell`)
  - in-memory history (cap 100) behind `/clipboard` routes.
- `src/workspaces.rs` — window-layout save/restore (omni Workspaces port):
  normalized-rect model + `workspaces.json` store in the user data dir,
  `/workspaces` routes. Platform backends: macOS shells out to the
  `opendeck-ctl` Swift helper (`ws-perm`/`ws-list`/`ws-restore` — CGWindowList +
  AX APIs, needs Accessibility permission), Linux uses `xdotool`/`xrandr` (X11
  only, Wayland reports unsupported), Windows uses the embedded
  `opendeck-ws.ps1` PowerShell helper (user32 P/Invoke).
- `src/controls.rs` — host hardware controls (`/controls` GET + POST): wifi
  (networksetup/nmcli), sound (osascript/amixer), bluetooth, keyboard layout,
  brightness. macOS compiles `opendeck-ctl.swift` once per run (TIS input
  sources, private DisplayServices brightness, IOBluetooth); Linux falls back to
  rfkill/wireless-tools/xrandr.
- `src/opendeck-ctl.swift` — macOS helper embedded via `include_str!`, compiled
  with `swiftc` into a temp dir on first use.
- `src/tui.rs` — ratatui/crossterm terminal UI for `--tui` (overview, devices,
  actions, logs tabs).
- `src/tls.rs` — self-signed cert generation/persistence (rcgen) for `--tls`;
  DER bytes exposed via `AppState::tls_cert` for the `/opendeck-cert.cer`
  download route.
- `open-deck-core` (`../open-deck-core`) — shared library this crate depends on:
  `src/protocol.rs` (serde wire types shared with every client), `src/tokens.rs`
  (named pairing-token store: the bootstrap token is the unrevocable `primary`
  (id 0, `full` scope); `full` clients mint/revoke additional tokens at runtime
  via `/auth/tokens` (`view` scope = WS stream
  - `GET /status` only, input messages rejected). Minted tokens are in-memory
    only), and `src/auth.rs` (constant-time compare, protected-path
    classification, view-scope allowlist, `AuthGate` throttle state). Normative
    spec: `README.md` in this crate — update `protocol.rs` and the spec
    together.

## Conventions

- Edition 2024; keep dependencies already in `Cargo.toml` unless the protocol
  genuinely requires otherwise.
- One broadcast frame is shared by all connected clients — do not encode
  per-client copies.
- The pairing token (24-char generated default; custom tokens under 16 chars
  trigger a startup warning) is the only auth — `auth::gate` requires it on
  every API path; do not log it.
- Client → server traffic is JSON text frames; server → client is JSON text
  (`hello`/`pong`/`error`) plus binary JPEG frames.
- WS hardening: inbound messages/frames capped at 64 KiB, server pings every 30
  s and drops clients silent for 120 s (`WS_*` consts in main.rs).
- The banner also prints the TLS cert SHA-256 fingerprint for clients that pin
  it; `--tls-only` disables the plaintext listener entirely.
- OS permissions differ per platform (Screen Recording/Accessibility on macOS,
  portal support on Wayland) — document changes rather than silently degrading
  capture or input.
