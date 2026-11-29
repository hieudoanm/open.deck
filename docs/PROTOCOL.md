# OpenDeck Protocol

OpenDeck turns an old phone into a "Steam Deck"-style remote desktop
companion for your PC. The phone connects to `open-deck-server` running on
your Windows / Linux / macOS machine over a single WebSocket connection.

- Transport: WebSocket (`ws://<host>:<port>/ws?token=<PAIRING_TOKEN>`)
- Media: binary frames containing JPEG-encoded screen frames
- Control: JSON text frames in both directions

The normative Rust types live in `server/src/protocol.rs`; keep this document
and that file in sync.

## Connection

The server prints a pairing token on startup (or via `--token` /
`OPENSDECK_TOKEN`). The client must pass it as the `token` query parameter or
the upgrade is rejected with `401`.

## Server → Client

### Text frames (JSON)

The first text frame after the upgrade is `hello`, sent before the first
binary frame:

```json
{
  "type": "hello",
  "version": 1,
  "name": "open-deck-server",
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
- `{"type":"pong"}` answers a client `ping`; `{"type":"error","message":"…"}`
  is reserved for server-side failures.

### `stats` — host metrics (every ~2s)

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

### Binary frames

Each binary WebSocket frame is one complete JPEG image of the primary
display, downscaled to fit `max_width`/`max_height` (default 1280). One encoded
frame is shared by all connected clients via broadcast.

## HTTP endpoints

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

`/ports/kill`, all `/clipboard` routes, `POST /controls`, all
`/workspaces` routes, `GET /ports/scan`, `GET /net/http`, and
`GET /system/env` require the pairing token — kill is destructive,
clipboard contents and window titles are private, workspaces mutate
host window state, port scans and HTTP fetches are reconnaissance/SSRF
surfaces, and env vars routinely contain credentials. `/ports/kill` sends SIGTERM by default,
SIGKILL when `"force":true`; the server's own pid and pid 0/1 are refused.

`/controls` reports host hardware toggles: `kind` is `toggle` (action
`"toggle"`), `cycle` (action `"next"`, e.g. keyboard layout), or `level`
(action `"set"` + `value` 0-100, e.g. brightness). `supported:false`
controls carry the reason in `detail`; `detail` otherwise holds extra
state (interface name, volume %, layout name).

## Client → Server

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

### Field notes

- Client `hello` is optional metadata (`name`, `version`); the server does not
  require it before accepting input.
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
