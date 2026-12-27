# Security policy

## Supported versions

The `master` branch and the rolling `latest` GitHub Release are supported. Security fixes are applied to the default branch first.

## Reporting a vulnerability

Do not disclose security vulnerabilities in public GitHub issues.

Please report privately through GitHub's private security advisory workflow for
this repository when available, or contact the maintainer through the channels
listed on <https://github.com/hieudoanm>.

Include reproduction steps, affected versions or commits, platform details, and
any relevant logs with secrets and personal data removed.

## Security posture

OpenDeck captures the host screen and accepts remote input control — it is a
remote-desktop tool, so the security model is the product:

- LAN-first: no cloud relay, accounts or internet dependency;
- pairing tokens are secrets — never logged, never committed, rotated on the
  user's demand;
- TLS modes (`tls_port`, `--tls-only`) exist for untrusted networks; plaintext
  mode is intended for trusted LANs only;
- remote input injection must only ever come from an authenticated, paired
  client.

## Sensitive areas

Extra review is required for changes involving:

- authentication, pairing-token generation and validation;
- the WebSocket control channel and message parsing;
- screen capture scope and frame encoding;
- input injection (keyboard/mouse synthesis);
- TLS configuration and certificate handling;
- file transfer paths, which must be sanitised against traversal.
