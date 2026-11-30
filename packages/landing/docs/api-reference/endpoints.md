# REST endpoints

`open-deck-server` exposes a small JSON API alongside the WebSocket stream. All
endpoints require a [pairing token](auth.md) — as `?token=<t>` or the
`X-OpenDeck-Token` header — except `/health`, `/opendeck-cert.cer` and the
static web UI.

Base URL: `http://<host>:<port>` (or `https://<host>:<tls-port>`). Responses are
`application/json` unless noted.

## Core

| Endpoint                        | Description                                                                                                                                |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `GET /health`                   | Liveness probe → `ok`                                                                                                                      |
| `GET /status`                   | `{clients, desktop_width, desktop_height, fps, stats?}` — `stats` is the latest host-metrics snapshot (same shape as the WS `stats` frame) |
| `GET /devices`                  | `[{id, name, addr, connected_at}]` — connected WS clients                                                                                  |
| `POST /devices/{id}/disconnect` | Kick a device by id                                                                                                                        |

## Actions

Named actions the desktop can trigger — media keys, custom key chords, or shell
commands. See [Actions](../guides/actions.md) for the full system.

| Endpoint                      | Description                                                                                        |
| ----------------------------- | -------------------------------------------------------------------------------------------------- |
| `GET /actions`                | `[{name, kind, detail}]` — `kind` is `"key"` or `"command"`; `detail` is the chord or command line |
| `POST /actions/run?token=<t>` | Body `{"name":"media-play-pause"}` — run an action                                                 |

Built-in actions: `media-play-pause`, `media-next`, `media-prev`, `volume-up`,
`volume-down`, `volume-mute`.

## Ports & processes

| Endpoint                                      | Description                                                                                                                      |
| --------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `GET /ports`                                  | Listening TCP + bound UDP endpoints with pid/process name                                                                        |
| `POST /ports/kill?token=<t>`                  | Body `{"pid":123,"force":false}` — SIGTERM by default, SIGKILL with `"force":true`. The server's own pid and pid 0/1 are refused |
| `GET /ports/check?target=host:port&timeout=3` | TCP connect probe → `{target, open}`                                                                                             |
| `GET /ports/find?start=8000&end=9000`         | First free localhost port in range → `{port}`                                                                                    |
| `GET /ports/scan?token=<t>&host=&ports=`      | Open-port scan. `ports` accepts `22,80` lists or `8000-8100` ranges; empty uses a common set → `{host, open_ports}`              |
| `GET /apps`                                   | Running processes `[{pid, name, cpu_percent, mem_bytes}]`                                                                        |

## Network diagnostics

| Endpoint                                    | Description                                                                                                 |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `GET /net/ip`                               | Public IP geo (ipify→ipinfo→ipapi fallback chain) + LAN interface addresses → `{public, interfaces}`        |
| `GET /net/dns?domain=&type=`                | DNS records via the host's resolvers. `type` is a comma list of `a,aaaa,cname,mx,ns,txt`; empty returns all |
| `GET /net/ping?host=&port=&count=&timeout=` | TCP connect latency → `{sent, successes, failures, loss_percent, avg_ms, results}`                          |
| `GET /net/whois?domain=&server=`            | whois lookup → `text/plain`                                                                                 |
| `GET /net/http?token=<t>&url=&method=`      | Fetch a URL through the host. Optional `data` body and `header=k:v,…` → `{status, content_type, body}`      |
| `GET /net/status`                           | statuspage.io probes for ~26 SaaS/dev services → `[{group, name, status}]`                                  |

## System

| Endpoint                                  | Description                                                                                          |
| ----------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `GET /system/env?token=<t>&prefix=&sort=` | Environment variables. The pairing-token env var is always excluded; `prefix` filters, `sort` orders |
| `GET /system/path?command=&sort=`         | PATH directories, or resolve `command` to its executable path                                        |
| `GET /system/disk?filter=&sort=`          | Per-mount disk usage `[{mount, name, fstype, total, used, free, used_percent}]`                      |

## Host tools

| Endpoint                                  | Description                                                                                                                |
| ----------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `GET /clipboard?token=<t>`                | Desktop clipboard history `[{id, content, is_url, created_at, copied_count}]` (in-memory, capped at 100 entries, ~2s poll) |
| `POST /clipboard?token=<t>`               | Body `{"content":"…"}` — write to the OS clipboard and record it                                                           |
| `DELETE /clipboard?token=<t>`             | Clear the clipboard history                                                                                                |
| `GET /controls`                           | `{"platform":"…","controls":[{id, label, kind, supported, on, value, detail}]}` — host hardware toggles                    |
| `POST /controls?token=<t>`                | Body `{"id":"wifi","action":"toggle","value":null}` — act on a control                                                     |
| `GET /workspaces?token=<t>`               | `{"supported":bool,"permission":"granted\|needed\|unsupported","workspaces":[…]}`                                          |
| `POST /workspaces?token=<t>`              | Body `{"name":"…"}` — capture the current window layout as a workspace                                                     |
| `POST /workspaces/{id}/restore?token=<t>` | Restore a saved layout → `{launched, failed_launch, placed, failed}`                                                       |
| `DELETE /workspaces/{id}?token=<t>`       | Delete a saved workspace                                                                                                   |

### Controls detail

`kind` determines the `action`/`value` fields for `POST /controls`:

- `"toggle"` — send `{"id":…, "action":"toggle"}` (wifi, sound, bluetooth,
  keyboard)
- `"cycle"` — send `{"action":"next"}` to advance (e.g. keyboard layout)
- `"level"` — send `{"action":"set","value":0-100}` (brightness)

`supported:false` controls carry the reason in `detail`; otherwise `detail`
holds extra state (interface name, volume %, layout name). Platform probes
differ — e.g. brightness uses a private macOS API and may report unsupported.

### Workspace JSON

```json
{
  "id": "…",
  "name": "coding",
  "windows": [
    {
      "id": "…",
      "app": "com.microsoft.VSCode",
      "title": "main.rs",
      "screen_id": 1,
      "zone": { "x": 0.0, "y": 0.0, "width": 0.5, "height": 1.0 }
    }
  ],
  "created_at": "…",
  "updated_at": "…"
}
```

`zone` is a 0–1 rect relative to the screen's visible frame (top-left origin);
`app` is the platform app id (bundle id on macOS, exe path/name elsewhere).
Workspaces persist in the user data dir (`workspaces.json`).

## Security notes

The whole API sits behind the pairing token rather than per-route allowlists,
because several endpoints are sensitive: `/ports/kill` is destructive, clipboard
contents and window titles are private, `/workspaces` mutates host window state,
port scans and `/net/http` are reconnaissance/SSRF surfaces, and `/system/env`
can expose credentials. Use `view`-scoped tokens (see [auth](auth.md)) for
read-only clients — they get `GET /status` only.

Endpoint availability is platform-dependent: capture/input need OS permissions,
workspaces need Accessibility (macOS) or X11 (Linux), and controls degrade
gracefully with `supported:false` where probes are unavailable.
