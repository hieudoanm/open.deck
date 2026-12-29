# Troubleshooting

Common failure modes and what to check, roughly in the order things break.

## The app can't connect at all

- **Wrong host/port** — the server binds `0.0.0.0:47821` by default. Use the
  host machine's LAN IP (e.g. `192.168.1.10`), not `localhost`, when connecting
  from a phone. `GET /net/ip` on the server shows its interfaces.
- **Firewall** — allow inbound TCP on the port (47821 plaintext, 47822 TLS).
  macOS may prompt for incoming-connection permission; Linux needs
  `ufw`/`firewalld`/`iptables` rules; Windows needs an inbound rule.
- **Token rejected (401)** — the pairing token is printed in the server startup
  banner (or set via `--token`/`OPENSDECK_TOKEN`). `--tui` shows it too. Failed
  attempts are throttled: 10 failures/60s per IP → `429`; wait a minute or
  restart the server.
- **TLS warnings** — self-signed certs always warn. On iOS you must install the
  profile _and_ enable full trust (see [TLS](tls.md)); on desktop browsers you
  can proceed past the warning.

## Connected, but no picture

This is almost always **OS permissions**, not networking:

- **macOS** — the process running `open-deck-server` needs **Screen Recording**
  _and_ **Accessibility** (System Settings → Privacy & Security). If you run it
  from a terminal, grant permission to the terminal app; if launched by a
  companion app, grant it to that app. Changes require restarting the server.
  Note the capture silently produces no frames without Screen Recording.
- **Linux** — X11 works out of the box. **Wayland** needs portal support; if
  capture fails, check your compositor's xdg-desktop-portal setup or run an X11
  session.
- **Windows** — capture works without elevation.

Also check `GET /status` — `desktop_width`/`desktop_height` of `0` or missing
means capture found no monitor.

## Picture but no input

- **macOS** — input injection needs **Accessibility** permission (same pane as
  above). Without it, mouse/keyboard messages are silently dropped.
- **`view`-scoped token** — a token minted with `"scope":"view"` can watch but
  not control; input messages get an `error` frame. Check the `scope` field in
  the `hello` frame.
- **Android** — hardware keys and gestures need the app's accessibility service
  enabled (see [Mobile app — Android](mobile-native-android.md)).

## Web UI quirks

- **Screen sleeps anyway** — you're on `http://`, not `https://`. iOS only
  exposes Screen Wake Lock in a secure context; use the TLS port and install the
  cert profile (see [TLS](tls.md)).
- **Blank page at `/`** — the embedded UI is built from
  `packages/apps/cross/tauri/mobile`; if you run a server binary without
  `crates/open-deck-server/web/` populated, only the API works. Rebuild with
  `make web` from the repo root.
- **`wss://` fails after installing the profile** — profile installed but _full
  trust_ not enabled: Settings → General → About → Certificate Trust Settings.

## Companion app issues

- **"Server not found" / can't spawn** — native companions (GTK/SwiftUI/WinUI)
  locate `open-deck-server` on PATH or in known locations, then parse its stdout
  banner for host/port/token. If you installed the binary somewhere unusual,
  start it manually and use the web console's connect form instead
  (`packages/apps/cross/tauri/desktop` can't spawn processes — it's a browser).
- **QR opens nothing** — the QR encodes
  `opendeck://connect?host=…&port=…&token=…`, which only the native companions
  register as a deep link. For phones use the web URL or
  `packages/apps/cross/tauri/mobile`'s pairing parser instead.

## Performance

- **Choppy stream** — lower `--fps` (default 15) or `--quality` (default 70), or
  reduce `--max-width` (default 1280). Capture only runs while at least one
  client is connected.
- **High host CPU** — check `GET /apps` for the culprit; the JPEG encode is
  per-frame shared across clients, so adding phones doesn't multiply encode
  cost, but input injection and stats polling add a little.

## Still stuck

- `GET /health` → `ok` confirms the server is up.
- `GET /status` shows client count, packages/apps/desktop/stream resolution and
  the latest host stats — the fastest way to tell "server problem" from "client
  problem".
- The wire protocol is documented in [Protocol](../concepts/protocol.md) and the
  full endpoint reference in [REST endpoints](../api-reference/endpoints.md) —
  useful when building a custom client.
