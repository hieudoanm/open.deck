# open-deck-server

Companion server for [OpenDeck](../README.md): captures your primary monitor
and streams it to a phone over WebSocket, then injects the phone's touch,
keyboard, and mouse input back into the desktop.

## Run

```bash
cargo build --release -p open-deck-server   # from repo root
./target/release/open-deck-server
```

The server prints a pairing token on startup — enter it (with your PC's LAN IP
and port `47821`) in the Android or iOS app, or scan the QR code from a
desktop companion app.

```bash
./target/release/open-deck-server --port 47821 --fps 20 --quality 80
./target/release/open-deck-server --token MYTOKEN   # or OPENSDECK_TOKEN
./target/release/open-deck-server --bind 192.168.1.10
./target/release/open-deck-server --tls-port 8443     # HTTPS port (default: --port + 1)
./target/release/open-deck-server --tui              # interactive terminal UI
```

The server always serves the web UI over both HTTP (`--port`) and HTTPS
(`--tls-port`, default `--port + 1`) with an auto-generated self-signed
certificate (stored under the user data dir, e.g.
`~/Library/Application Support/opendeck/`). The startup banner prints the
HTTPS URL and a QR code that opens the secure web UI. HTTPS is what makes
`navigator.wakeLock` work in mobile Safari — iOS only exposes the Screen
Wake Lock API in a secure context.

To trust the cert on an iPhone (one-time setup):

1. Open `http://<pc-ip>:47821/opendeck-cert.cer` in Safari and install the
   downloaded profile (Settings → Profile Downloaded → Install).
2. Settings → General → About → Certificate Trust Settings → enable full
   trust for the OpenDeck certificate.
3. Reopen the `https://<pc-ip>:47822/` URL from the QR code — the page now
   counts as secure and the screen stays awake.

`--tui` replaces the startup banner with tabs for crates/open-deck-server/pairing info, host
stats, connected devices, actions, and logs. Use `Tab`/`1`-`4` to switch,
`↑`/`↓` to select, `Enter` to run an action or disconnect a device, and `q` to
quit.

## Endpoints

Quick reference (the full wire spec is in the [Protocol](#protocol) section):

| Route     | Purpose                                         |
| --------- | ----------------------------------------------- |
| `/health` | Liveness check (`ok`)                           |
| `/status` | JSON: connected clients, desktop size, FPS      |
| `/ws`     | WebSocket upgrade — requires `?token=<PAIRING>` |

## Protocol

Wire format: WebSocket transport (`ws://<host>:<port>/ws?token=<PAIRING_TOKEN>`),
binary frames containing JPEG-encoded screen frames, JSON text frames in both
directions. The normative Rust types live in [`src/protocol.rs`](src/protocol.rs);
keep this document and that file in sync.

### Connection

The server prints a pairing token on startup (or via `--token` /
`OPENSDECK_TOKEN`). **Every API endpoint requires it** — pass it as the
`token` query parameter or the `X-OpenDeck-Token` header, or the request is
rejected with `401` (the WebSocket upgrade with `401` before upgrade).
Only `/health`, `/opendeck-cert.cer` and the static web UI are public.
Failed auth attempts are throttled per client IP (10 failures per 60s →
`429`). The token is compared in constant time.

#### Token scopes and management

Tokens carry a permission scope. The bootstrap pairing token is always
`full` and cannot be revoked. A `full` client can mint additional named
tokens at runtime:

| Endpoint                             | Description                                                                                   |
| ------------------------------------ | --------------------------------------------------------------------------------------------- |
| `GET /auth/tokens?token=<t>`         | List `[{id,name,scope,created_at,primary}]` — secrets are never returned                      |
| `POST /auth/tokens?token=<t>`        | Body `{"name":"tv","scope":"view"}` → `{id,name,scope,token}` (secret shown once)             |
| `DELETE /auth/tokens/{id}?token=<t>` | Revoke a minted token and disconnect every device using it (primary id `0` cannot be revoked) |

- `full` — stream + input injection + every API endpoint.
- `view` — the WebSocket stream (input messages get an `error` reply) and
  `GET /status` only; all other API paths return `403`.

Minted tokens are in-memory only and disappear on server restart. The
server's `hello` frame reports the connecting token's `scope` so clients
can render a view-only UI.

The server can also run with `--tls-only` to disable the plaintext `ws://`
listener entirely; clients then use `wss://<host>:<tls-port>/ws?token=…`
(the TLS port serves the same router). The startup banner prints the
cert's SHA-256 fingerprint for pinning.

### Server → Client

#### Text frames (JSON)

The first text frame after the upgrade is `hello`, sent before the first
binary frame:

```json
{
  "type": "hello",
  "version": 1,
  "name": "open-deck-server",
  "scope": "full",
  "desktop_width": 1920,
  "desktop_height": 1080,
  "stream_width": 1280,
  "stream_height": 720,
  "fps": 15,
  "max_fps": 15
}
```

Field notes:

- `desktop_*` is the captured monitor's native resolution; `stream_*` is the
  resolution of the JPEG frames actually sent (downscaled to `max_width`).
- `fps` is the configured capture rate; `max_fps` is the current ceiling.
- `scope` is `"full"` or `"view"` — the permission level of the token this
  client authenticated with (see Token scopes above).
- `{"type":"pong"}` answers a client `ping`; `{"type":"error","message":"…"}`
  reports rejected messages (e.g. input sent with a `view` token) and
  server-side failures.

#### `stats` — host metrics (every ~2s)

While a session is connected, the server pushes a `stats` text frame roughly
every 2 seconds with host (desktop machine) metrics:

```json
{
  "type": "stats",
  "cpu_percent": 12.5,
  "mem_used": 8589934592,
  "mem_total": 17179869184,
  "swap_used": 0,
  "swap_total": 2147483648,
  "disk_used": 322122547200,
  "disk_total": 494384795648,
  "net_rx_rate": 15234,
  "net_tx_rate": 4210,
  "net_interfaces": [
    { "name": "en0", "rx_rate": 12000, "tx_rate": 3100 },
    { "name": "lo0", "rx_rate": 0, "tx_rate": 0 }
  ],
  "uptime_secs": 3600,
  "battery_percent": 87.5,
  "battery_state": "discharging",
  "memory_pressure": 12.0,
  "host_model": "Mac16,1",
  "cpu_brand": "Apple M4 Pro",
  "physical_cores": 14,
  "logical_cores": 14,
  "load_avg_1": 2.35,
  "load_avg_5": 1.8,
  "load_avg_15": 1.42,
  "mem_active": 9663676416,
  "mem_wired": 2147483648,
  "mem_compressed": 1073741824,
  "mem_cached": 3221225472,
  "mem_inactive": 4294967296,
  "mem_free": 1073741824,
  "disk_free": 172000000000,
  "disk_purgeable": 8000000000
}
```

Field notes:

- All sizes are **bytes**; `net_rx_rate`/`net_tx_rate` are **bytes per second**
  measured server-side (sum of `net_interfaces`).
- `net_interfaces` lists per-interface rates (name + rx/tx bytes/sec);
  omitted when empty.
- `disk_*` describes the root filesystem (or first mounted disk);
  `disk_free` is the user-available space and `disk_purgeable` is APFS
  purgeable space (macOS only, omitted elsewhere).
- `host_model` is `hw.model` on macOS, the DMI product name on Linux, and
  the Windows edition string on Windows; `cpu_brand`, `physical_cores`, and
  `logical_cores` describe the CPU.
- `load_avg_1`/`load_avg_5`/`load_avg_15` are the 1/5/15-minute load
  averages; omitted where the platform cannot report them.
- `mem_active`/`mem_wired`/`mem_compressed`/`mem_cached`/`mem_inactive`/
  `mem_free` are a platform-dependent memory breakdown (macOS `vm_stat`,
  Linux `/proc/meminfo`); all are omitted on Windows.
- `battery_percent`/`battery_state` are omitted when the host has no battery
  (desktop machines). `battery_state` is `"charging"`, `"discharging"`,
  `"full"`, `"ac"`, `"battery"`, or `"unknown"`.
- `memory_pressure` is a 0–100 pressure score (higher = more pressure);
  omitted on platforms without a probe (Windows).
- Clients use this to render "desktop" stat cards; phone-local stats remain
  client-side.
- `GET /status` embeds the latest `stats` snapshot under a `stats` key so
  desktop companion apps can show a compact host meter without a WebSocket.

#### Binary frames

Each binary WebSocket frame is one complete JPEG image of the primary
display, downscaled to fit `max_width`/`max_height` (default 1280). One encoded
frame is shared by all connected clients via broadcast.

### HTTP endpoints

In addition to the WebSocket, the server exposes small JSON endpoints used by
the desktop companions:

| Endpoint                                    | Description                                                                                           |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `GET /health`                               | Liveness probe → `ok`                                                                                 |
| `GET /status`                               | `{clients, desktop_width, desktop_height, fps, stats?}` — `stats` is the latest host-metrics snapshot |
| `GET /devices`                              | `[{id, name, addr, connected_at}]` — connected clients                                                |
| `POST /devices/{id}/disconnect`             | Kick a device                                                                                         |
| `GET /actions`                              | `[{name, kind, detail}]` — available actions                                                          |
| `POST /actions/run?token=<t>`               | Body `{"name":"…"}` — run an action (requires pairing token)                                          |
| `GET /ports`                                | Listening TCP + bound UDP endpoints with pid/process                                                  |
| `POST /ports/kill?token=<t>`                | Body `{"pid":123,"force":false}` — SIGTERM/SIGKILL a pid                                              |
| `GET /apps`                                 | Running processes `[{pid,name,cpu_percent,mem_bytes}]`                                                |
| `GET /clipboard?token=<t>`                  | Desktop clipboard history `[{id,content,is_url,created_at,copied_count}]`                             |
| `POST /clipboard?token=<t>`                 | Body `{"content":"…"}` — write to OS clipboard + record                                               |
| `DELETE /clipboard?token=<t>`               | Clear desktop clipboard history                                                                       |
| `GET /controls`                             | `{"platform":"…","controls":[{id,label,kind,supported,on,value,detail}]}`                             |
| `POST /controls?token=<t>`                  | Body `{"id":"wifi","action":"toggle","value":null}` — act on a control                                |
| `GET /workspaces?token=<t>`                 | `{"supported":bool,"permission":"granted\|needed\|unsupported","workspaces":[…]}`                     |
| `POST /workspaces?token=<t>`                | Body `{"name":"…"}` — capture current window layout → workspace JSON                                  |
| `POST /workspaces/{id}/restore?token=<t>`   | Restore a saved layout → `{launched,failed_launch,placed,failed}`                                     |
| `DELETE /workspaces/{id}?token=<t>`         | Delete a saved workspace                                                                              |
| `GET /ports/check?target=h:p&timeout=3`     | TCP connect probe → `{target, open}`                                                                  |
| `GET /ports/find?start=8000&end=9000`       | First free localhost port → `{port}`                                                                  |
| `GET /ports/scan?token=<t>&host=&ports=`    | Open-port scan (`ports` = `22,80` or `8000-8100`, empty = common set) → `{host, open_ports}`          |
| `GET /net/ip`                               | Public IP geo (ipify→ipinfo→ipapi) + LAN interface addresses → `{public, interfaces}`                 |
| `GET /net/dns?domain=&type=`                | DNS records via host resolvers (`type` = comma list of a,aaaa,cname,mx,ns,txt; empty = all)           |
| `GET /net/ping?host=&port=&count=&timeout=` | TCP connect latency → `{sent, successes, failures, loss_percent, avg_ms, results}`                    |
| `GET /net/whois?domain=&server=`            | whois lookup → `text/plain`                                                                           |
| `GET /net/http?token=<t>&url=&method=`      | Fetch a URL through the host (`data`, `header=k:v,…`) → `{status, content_type, body}`                |
| `GET /net/status`                           | statuspage.io probes for ~26 SaaS/dev services → `[{group, name, status}]`                            |
| `GET /system/env?token=<t>&prefix=&sort=`   | Environment variables (pairing token env var always excluded)                                         |
| `GET /system/path?command=&sort=`           | PATH dirs, or resolve `command` → its executable path                                                 |
| `GET /system/disk?filter=&sort=`            | Per-mount disk usage `[{mount, name, fstype, total, used, free, used_percent}]`                       |

Workspace JSON: `{id, name, windows:[{id, app, title, screen_id, zone}],
created_at, updated_at}` where `zone` is `{x,y,width,height}` — a 0...1
rect relative to the screen's visible frame (top-left origin), and `app`
is the platform app id (bundle id on macOS, exe path/name elsewhere).

All endpoints in the table above require the pairing token (see
Connection); the `?token=<t>` annotations are shown for clarity. Kill is
destructive, clipboard contents and window titles are private,
workspaces mutate host window state, port scans and HTTP fetches are
reconnaissance/SSRF surfaces, and env vars routinely contain credentials —
which is why the whole API sits behind the token rather than a per-route
allowlist. `/ports/kill` sends SIGTERM by default,
SIGKILL when `"force":true`; the server's own pid and pid 0/1 are refused.

`/controls` reports host hardware toggles: `kind` is `toggle` (action
`"toggle"`), `cycle` (action `"next"`, e.g. keyboard layout), or `level`
(action `"set"` + `value` 0-100, e.g. brightness). `supported:false`
controls carry the reason in `detail`; `detail` otherwise holds extra
state (interface name, volume %, layout name).

### Client → Server

All client messages are JSON text frames. Unknown or malformed messages are
dropped with a server-side warning.

```json
{"type":"hello","name":"Pixel 4","version":1}

{"type":"mouse_move","x":640,"y":360}
{"type":"mouse_button","button":"left","state":"down"}
{"type":"mouse_button","button":"left","state":"up"}
{"type":"scroll","dx":0,"dy":-3}

{"type":"key","key":"a","state":"down"}
{"type":"key","key":"a","state":"up"}
{"type":"key","key":"Return","state":"press"}

{"type":"text","text":"hello world"}

{"type":"run_action","name":"media-play-pause"}

{"type":"ping"}
```

#### Field notes

- Client `hello` is optional metadata (`name`, `version`); the server does not
  require it before accepting input.
- Clients authenticated with a `view`-scoped token may send `hello`/`ping`
  only — `mouse_*`, `scroll`, `key`, `text` and `run_action` are rejected
  with an `error` frame.
- `x`/`y` for `mouse_move` are **absolute desktop pixels**, not normalized
  coordinates. Clients should scale touch coordinates from stream space into
  desktop space using `desktop_*` / `stream_*` from the server `hello` frame.
- `button` is one of `"left"`, `"right"`, `"middle"`, `"back"`, `"forward"`.
- `state` is `"down"`, `"up"`, or `"press"` (down+up).
- `key` accepts either a single character (`"a"`, `"A"`, `"1"`, `" "`), a key
  name (`"Return"`, `"Escape"`, `"Backspace"`, `"Tab"`, `"ArrowUp"`,
  `"ArrowDown"`, `"ArrowLeft"`, `"ArrowRight"`, `"F1"`–`"F12"`, `"Control"`,
  `"Alt"`, `"Shift"`, `"Super"`, …), or a `"Control+S"`-style chord for
  `key`/`state:"press"`.
- `scroll` `dx`/`dy` are wheel ticks (positive `dy` scrolls down, positive
  `dx` scrolls right).
- `text` types a literal string through the OS text-input path.
- `run_action` triggers a server-side action (media keys, custom commands —
  see `GET /actions`).
- The server replies `{"type":"pong"}` to `ping`.

## Platform notes

- **macOS**: grant **Screen Recording** and **Accessibility** permissions to
  the process running the server.
- **Windows**: capture works without elevation; input injection uses standard
  user input.
- **Linux**: X11 works out of the box; Wayland capture needs portal support.

## License

MIT
