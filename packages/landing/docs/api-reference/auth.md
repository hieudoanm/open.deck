# Authentication

Every API endpoint — REST and WebSocket — requires a pairing token. The token is
the only auth OpenDeck has; there are no accounts, sessions or cloud services.

## Passing the token

Two equivalent mechanisms, on every endpoint:

- **Query parameter** — `?token=<TOKEN>` (what the QR codes and companion apps
  use; convenient for browsers and `curl`)
- **Header** — `X-OpenDeck-Token: <TOKEN>` (avoids the token landing in URLs,
  proxies and logs)

```sh
curl -H 'X-OpenDeck-Token: my-secret' http://192.168.1.10:47821/status
curl 'http://192.168.1.10:47821/status?token=my-secret'
```

Requests without a valid token get `401`; the WebSocket upgrade is rejected with
`401` before the handshake completes. The token is compared in constant time,
and failed attempts are throttled per client IP — 10 failures inside 60 seconds
returns `429`.

## Public routes

Only three paths skip auth:

| Route                    | Why it's public                                   |
| ------------------------ | ------------------------------------------------- |
| `GET /health`            | Liveness probe (`ok`) for monitoring              |
| `GET /opendeck-cert.cer` | TLS certificate download for device trust setup   |
| Static web UI            | `GET /` and unmatched paths serve the embedded UI |

Everything else — including the entire REST surface and `/ws` — is gated.

## Scopes

Tokens carry a permission scope:

- **`full`** — everything: the stream, input injection, and all API endpoints.
- **`view`** — read-only. The WebSocket delivers frames and `stats`, but every
  input message (`mouse_*`, `scroll`, `key`, `text`, `run_action`) is rejected
  with an `error` frame; REST access is limited to `GET /status`. All other
  paths return `403`.

The bootstrap pairing token printed on startup (or set via `--token` /
`OPENSDECK_TOKEN`) is always `full` and **cannot be revoked** — losing it means
restarting the server.

The server's `hello` frame reports the connecting token's `scope`, so clients
can render a view-only UI automatically.

## Minting and revoking tokens

A `full` client can mint additional named tokens at runtime — useful for giving
a TV or kiosk view-only access without handing out the master token:

| Endpoint                             | Description                                                                                 |
| ------------------------------------ | ------------------------------------------------------------------------------------------- |
| `GET /auth/tokens?token=<t>`         | List `[{id, name, scope, created_at, primary}]` — secrets are never returned                |
| `POST /auth/tokens?token=<t>`        | Body `{"name":"tv","scope":"view"}` → `{id, name, scope, token}` — the secret is shown once |
| `DELETE /auth/tokens/{id}?token=<t>` | Revoke a minted token and disconnect every device using it                                  |

```sh
# Mint a view-only token for the living-room TV
curl -X POST -H 'X-OpenDeck-Token: <full-token>' \
  -H 'Content-Type: application/json' \
  -d '{"name":"tv","scope":"view"}' \
  http://192.168.1.10:47821/auth/tokens
# → {"id":"a1b2…","name":"tv","scope":"view","token":"…"}

# Revoke it later (primary id "0" cannot be revoked)
curl -X DELETE -H 'X-OpenDeck-Token: <full-token>' \
  http://192.168.1.10:47821/auth/tokens/a1b2…
```

Minted tokens are **in-memory only** — they disappear when the server restarts.
There is currently no persistence or expiry; treat minted tokens with the same
care as the pairing token.

## TLS transport

Auth is identical over TLS — use `wss://` for the WebSocket and `https://` for
REST when connecting to the TLS port (`--tls-port`, default `--port + 1`). See
[TLS & secure contexts](../guides/tls.md) for certificate setup and
`--tls-only`.
