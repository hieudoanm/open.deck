# open-deck-server

Companion server for [OpenDeck](../README.md): captures your primary monitor
and streams it to a phone over WebSocket, then injects the phone's touch,
keyboard, and mouse input back into the desktop.

## Run

```bash
cd server
cargo build --release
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

`--tui` replaces the startup banner with tabs for server/pairing info, host
stats, connected devices, actions, and logs. Use `Tab`/`1`-`4` to switch,
`↑`/`↓` to select, `Enter` to run an action or disconnect a device, and `q` to
quit.

## Endpoints

| Route     | Purpose                                         |
| --------- | ----------------------------------------------- |
| `/health` | Liveness check (`ok`)                           |
| `/status` | JSON: connected clients, desktop size, FPS      |
| `/ws`     | WebSocket upgrade — requires `?token=<PAIRING>` |

## Protocol

Wire format (JSON control frames + binary JPEG frames) is specified in
[`docs/PROTOCOL.md`](../docs/PROTOCOL.md) and implemented in `src/protocol.rs`.

## Platform notes

- **macOS**: grant **Screen Recording** and **Accessibility** permissions to
  the process running the server.
- **Windows**: capture works without elevation; input injection uses standard
  user input.
- **Linux**: X11 works out of the box; Wayland capture needs portal support.

## License

MIT OR Apache-2.0
