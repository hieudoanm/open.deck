# Server

`open-deck-server` is the Rust binary in `crates/open-deck-server/`. It captures
your primary monitor, streams JPEG frames to connected phones, and injects the
input it receives back into your session.

## Flags

| Flag               | Default        | What it does                                                                |
| ------------------ | -------------- | --------------------------------------------------------------------------- |
| `--port <N>`       | `47821`        | TCP port to listen on                                                       |
| `--bind <ADDR>`    | `0.0.0.0`      | Bind address (`127.0.0.1` for this machine only)                            |
| `--fps <N>`        | `15`           | Stream frames per second                                                    |
| `--quality <N>`    | `70`           | JPEG quality, 1–100                                                         |
| `--max-width <PX>` | `1280`         | Max stream width; height scales to keep aspect                              |
| `--token <TOKEN>`  | random         | Pairing token (also `OPENSDECK_TOKEN` env var)                              |
| `--actions <PATH>` | `actions.json` | JSON actions file (`$XDG_CONFIG_HOME/opendeck/actions.json` or `~/.config`) |
| `--tui`            | off            | Interactive terminal UI instead of the startup banner                       |
| `--tls-port <N>`   | `--port + 1`   | HTTPS/WSS port for the web UI (secure context for Screen Wake Lock)         |
| `--tls-only`       | off            | Serve only the TLS listener — clients must use `wss://`                     |

```sh
open-deck-server --port 47821 --fps 20 --quality 80 --token my-secret
```

TLS is always enabled for the web UI; the self-signed cert is served at
`/opendeck-cert.cer`. See [TLS & secure contexts](tls.md) for certificate setup,
`wss://` clients, and `--tls-only`.

## Terminal UI

`--tui` replaces the startup banner with an interactive ratatui/curs… UI — four
tabs: **server** (pairing info, endpoints), **stats** (host metrics),
**devices** (connected clients — `Enter` disconnects), and **actions** (run a
configured action). `Tab`/`1`–`4` switch tabs, `↑`/`↓` select, `q` quits.

Note: quitting the TUI exits the server process — the capture loop has no
separate shutdown path.

## Related

- [REST endpoints](../api-reference/endpoints.md) and
  [Authentication](../api-reference/auth.md) — the HTTP API and token scopes
- [Actions](actions.md) — `--actions` file format and the action runner
- [Troubleshooting](troubleshooting.md) — permissions, no-frames, token issues

## Notes

- **Multiple phones** can connect at once — every client gets every frame and
  every client's input is injected (think "shared remote").
- **Firewall** — the server binds all interfaces by default so phones on the LAN
  can reach it; allow the port in your OS firewall.
- **Performance** — capture only runs while at least one client is connected,
  and the capture loop sleeps between frames to hold `--fps`.
- **Token** — set `OPENSDECK_TOKEN` or `--token` for a stable token across
  restarts (handy for the QR-code companions, which embed it).
