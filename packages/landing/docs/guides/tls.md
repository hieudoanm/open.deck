# TLS & secure contexts

`open-deck-server` always runs a TLS listener for the web UI and WebSocket — no
configuration needed. It exists for one reason: **secure contexts**.

## Why TLS matters

Browsers only expose powerful APIs — including `navigator.wakeLock` (Screen Wake
Lock) — in a _secure context_: `https://`, `localhost`, or a trusted origin.
Serving the UI over plain `http://<lan-ip>` works for streaming, but iOS Safari
will let the screen sleep mid-session.

The HTTPS listener fixes this. Loading the UI from `https://<host>:<tls-port>/`
counts as secure, so the wake lock engages and the stream stays awake.

## Ports

| Flag             | Default                | What it does                                                                  |
| ---------------- | ---------------------- | ----------------------------------------------------------------------------- |
| `--port <N>`     | `47821`                | Plaintext HTTP/WS listener (also serves the web UI)                           |
| `--tls-port <N>` | `--port + 1` (`47822`) | HTTPS/WSS listener — same router, TLS transport                               |
| `--tls-only`     | off                    | Disable the plaintext listener entirely; clients must use `wss://`/`https://` |

Both listeners serve the same routes and the same WebSocket endpoint —
`/ws?token=…` works identically over `ws://` and `wss://`. The startup banner
prints the HTTPS URL and a QR code that opens the secure UI directly.

## The certificate

TLS uses an **auto-generated self-signed certificate**, persisted under the user
data dir (e.g. `~/Library/Application Support/opendeck/` on macOS,
`~/.local/share/opendeck/` on Linux) so it stays stable across restarts. The DER
bytes are downloadable at `GET /opendeck-cert.cer` — a public route, so clients
can fetch it before trusting anything.

Browsers will warn about the self-signed cert on first visit — that's expected.
For the wake lock you don't need to trust it system-wide on Android/desktop
(browsers allow proceeding past the warning), but **iOS requires installing the
profile and enabling full trust**:

1. On the iPhone, open `http://<pc-ip>:47821/opendeck-cert.cer` in Safari and
   install the downloaded profile (Settings → Profile Downloaded → Install).
2. Settings → General → About → Certificate Trust Settings → enable **full
   trust** for the OpenDeck certificate. Without this step the cert is
   "installed but not trusted" and `wss://` still fails.
3. Reopen the `https://<pc-ip>:47822/` URL (from the QR code or typed in) — the
   page is now a secure context and Screen Wake Lock works.

## `--tls-only` and fingerprint pinning

`--tls-only` removes the plaintext `ws://`/`http://` listener — useful on
untrusted networks where you don't want the token crossing the wire in clear
(including in `?token=` URLs and `X-OpenDeck-Token` headers, which are visible
to anyone on the path).

The startup banner prints the certificate's **SHA-256 fingerprint** for pinning
— verify it matches what clients see if you need assurance the cert hasn't been
swapped (e.g. after a user-data-dir wipe regenerates it).

## Client URLs

| Transport | Web UI                  | WebSocket                       |
| --------- | ----------------------- | ------------------------------- |
| Plaintext | `http://<host>:47821/`  | `ws://<host>:47821/ws?token=…`  |
| TLS       | `https://<host>:47822/` | `wss://<host>:47822/ws?token=…` |

Native apps (Android/iOS/macOS/Linux/Windows companions and the desktop web
console) default to `ws://`/`http://` and work fine on a trusted LAN. Switch
them to the TLS port when running `--tls-only` or crossing untrusted networks.
