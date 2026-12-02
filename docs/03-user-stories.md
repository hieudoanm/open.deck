# 03 — User Stories

- **As a PC user**, I want to stream my desktop to my phone over LAN.
  _Acceptance:_ server streams JPEG frames; phone renders them.
- **As a user**, I want to control the PC from the phone. _Acceptance:_
  touch/keyboard/mouse messages inject via `enigo`.
- **As a user**, I want pairing without typing tokens. _Acceptance:_
  desktop companion shows a QR; phone scans/connects.
- **As a security-conscious user**, I want optional TLS-only mode.
  _Acceptance:_ `--tls-only` disables plaintext WS.
- **As a desktop user**, I want a companion to manage the server.
  _Acceptance:_ macOS/Linux/Windows/web companions start/stop it.
