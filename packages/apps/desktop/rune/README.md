# OpenDeck Desktop (Rune)

Native Rust desktop console for `open-deck-server`, built with Rune instead of
a browser/webview shell. It ports the React/Tauri reference console in
`../tauri` with a Linear-inspired minimalist visual style.

## Run

Start `open-deck-server` on the host, then:

```bash
cd packages/apps/desktop/rune
cargo run
```

Enter the host, port, and pairing token, or paste an
`opendeck://connect?host=…&port=…&token=…` link.

For launchers and smoke tests, connection details can be supplied through the
environment:

```bash
OPENDECK_HOST=127.0.0.1 \
OPENDECK_PORT=47821 \
OPENDECK_TOKEN=<token> \
OPENDECK_AUTOCONNECT=1 \
cargo run
```

## Features

- Live JPEG screen stream with pointer, scroll, keyboard, text, and common
  shortcut forwarding.
- Overview with host metrics, connected devices, and server actions.
- Pairing QR and launch-command reference.
- Host tools: system, ports, apps, clipboard, controls, workspaces.
- Network tools: public IP and DNS lookup.
- Local tools: bookmarks, calculator, unit converter, information widgets,
  clock utilities, and world clock.

The app expects a running server; it does not spawn or bundle
`open-deck-server`. The normative protocol is documented in
`../../../crates/open-deck-server/README.md`.
