# Protocol

OpenDeck uses a single WebSocket connection per client:

```text
ws://<host>:<port>/ws?token=<PAIRING_TOKEN>
```

Use `wss://` and the TLS port (`--tls-port`, default `--port + 1`) for a secure
context — see [TLS](../guides/tls.md). The token also works as the
`X-OpenDeck-Token` header where the transport allows it; tokens carry a
`full`/`view` scope — see [Authentication](../api-reference/auth.md).

- **Media:** binary frames, each one complete JPEG image of the primary display
  downscaled to `max_width`/`max_height`.
- **Control:** JSON text frames in both directions.

The full normative description lives in the repository:
[`crates/open-deck-server/README.md`](https://github.com/hieudoanm/open.deck/blob/master/crates/open-deck-server/README.md).

## Server → client

The first text frame after the upgrade is `hello`:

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

`desktop_*` is the monitor's native resolution; `stream_*` is the resolution of
the JPEG frames actually sent. `fps` is the configured capture rate, `max_fps`
the current ceiling. `scope` is `"full"` or `"view"` — the permission level of
the token this client authenticated with; `view` clients get frames and `stats`
but every input message is rejected with an `error` frame.
`{"type":"error","message":"…"}` is reserved for rejected messages and
server-side failures.

## Host stats

While at least one client is connected, the server pushes a `stats` text frame
roughly every 2 seconds with host metrics — CPU, memory (used/total plus a
platform-dependent breakdown), swap, disk, per-interface network rates, uptime,
battery, memory pressure, CPU model/cores, load averages, and host model. All
sizes are bytes; rates are bytes/second. Fields are omitted where the platform
can't report them (e.g. battery on desktops, memory breakdown on Windows).
`GET /status` embeds the latest snapshot so non-WS clients can poll it.

## Client → server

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

The server answers `{"type":"pong"}` to `ping`. `run_action` triggers a
server-side [action](../guides/actions.md) (media keys, custom commands) —
`full`-scoped tokens only.

Client `hello` (`{"type":"hello","name":"Pixel 4","version":1}`) is optional
metadata; the server does not require it before accepting input.

## Field notes

- `x`/`y` for `mouse_move` are **absolute desktop pixels**. Scale touch
  coordinates from stream space into desktop space using `desktop_*` /
  `stream_*` from the server `hello` frame.
- `button` is `"left"`, `"right"`, `"middle"`, `"back"` or `"forward"`; `state`
  is `"down"`, `"up"` or `"press"`.
- `key` accepts a single character, a key name (`"Return"`, `"ArrowUp"`,
  `"F1"`–`"F12"`, `"Control"`, `"Alt"`, `"Shift"`, …) or a `"Control+S"`-style
  chord with `state:"press"`.
- `scroll` `dx`/`dy` are wheel ticks; positive `dy` scrolls down, positive `dx`
  scrolls right.
- `text` types a literal string through the OS text-input path.
- Clients authenticated with a `view`-scoped token may send `hello`/`ping` only
  — `mouse_*`, `scroll`, `key`, `text` and `run_action` get an `error` reply.

Because the protocol is plain JSON over WebSocket, third-party clients — a
touchscreen kiosk, a Stream Deck hardware button bridge, a status dashboard —
are trivial to write.
