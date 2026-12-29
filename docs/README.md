# open.deck — Product Specification

Product strategy · Functional requirements · Architecture · Data model ·
Delivery roadmap

> This document is the product-strategy source. The normative implementation set
> is [`00`–`12`](#normative-documents). Where this document and the numbered
> documents disagree on implementation detail, the numbered documents govern.
> The wire protocol spec lives in `crates/open-deck-server/README.md`.

## Normative documents

| #   | Document                                                 | Governs                                                   |
| --- | -------------------------------------------------------- | --------------------------------------------------------- |
| 00  | [`00-overview.md`](00-overview.md)                       | Product vision and scope                                  |
| 01  | [`01-requirements.md`](01-requirements.md)               | Functional/non-functional requirements                    |
| 02  | [`02-features.md`](02-features.md)                       | User-visible behaviour                                    |
| 03  | [`03-user-stories.md`](03-user-stories.md)               | User goals and acceptance scenarios                       |
| 04  | [`04-architecture.md`](04-architecture.md)               | Server/client boundaries, protocol, app surfaces          |
| 05  | [`05-data-model.md`](05-data-model.md)                   | Protocol messages, pairing, frame/control channels        |
| 06  | [`06-api-specification.md`](06-api-specification.md)     | WebSocket protocol, CLI flags, app surfaces               |
| 07  | [`07-ui-ux-design.md`](07-ui-ux-design.md)               | Mobile/packages/apps/cross/tauri/desktop UX, landing site |
| 08  | [`08-tech-stack.md`](08-tech-stack.md)                   | Allowed technologies and dependency policy                |
| 09  | [`09-testing-strategy.md`](09-testing-strategy.md)       | Test layers, fixtures, acceptance criteria                |
| 10  | [`10-implementation-plan.md`](10-implementation-plan.md) | Phased delivery plan                                      |
| 11  | [`11-deployment.md`](11-deployment.md)                   | CI, releases, GitHub Pages                                |
| 12  | [`12-operations.md`](12-operations.md)                   | Operations: monitoring, security, rollback                |

---

## 1. Product vision

Turn an old phone into a "Steam Deck"-style remote desktop companion for your
PC: a companion server on Windows/Linux/macOS streams the desktop to the phone
over LAN WebSocket; the phone sends touch/keyboard/mouse input back. No cloud.

## 2. Target users

| Persona     | Primary need                      | Desired outcome                 |
| ----------- | --------------------------------- | ------------------------------- |
| PC user     | Use phone as remote display+input | Pair → stream → control desktop |
| Self-hoster | LAN-only, no accounts             | Direct WS, token pairing        |

## 3. Scope and priorities

- **P0** — Rust/Axum server (xcap capture + enigo input), WebSocket protocol,
  web client (Vite→Tauri mobile), native iOS/Android apps, desktop companions,
  landing site.
- **P1** — TLS-only mode, additional desktop platforms.

## 4. Functional requirements

See [`01-requirements.md`](01-requirements.md).

## 5. User journeys

### Journey A — Pair and control

1. Start server → it prints a pairing token (+ QR for desktop apps).
2. Open the phone app/web client → enter token or scan QR → connect
   `ws://<host>:<port>/ws?token=<token>` → streamed desktop + input.

### Journey B — Manage the server

1. Use a desktop companion (macOS SwiftUI / Linux GTK4 / Windows WinUI / web
   console) to start/stop the server.

## 6. Application surface

| Surface                                     | Purpose                                  |
| ------------------------------------------- | ---------------------------------------- |
| `crates/open-deck-server/`                  | Rust companion server + embedded web UI  |
| `packages/apps/cross/tauri/mobile/`         | React+Vite client (Tauri-wrapped mobile) |
| `packages/apps/native/mobile/{ios,android}` | Native mobile apps                       |
| `packages/apps/desktop/{native,web}`        | Native + web companions                  |
| `packages/landing`                          | Next.js site → GitHub Pages              |
| `assets/`                                   | Branding/demo sources                    |

## 7. Technical architecture

See [`04-architecture.md`](04-architecture.md) and
`crates/open-deck-server/README.md` (protocol spec).

## 8. Current implementation status

Server, web client, mobile apps, desktop companions, and landing all present;
wire protocol versioned in `crates/open-deck-core/src/protocol.rs`.

## 9. Non-functional requirements

See [`01-requirements.md`](01-requirements.md).

## 10. Design and UX

See [`07-ui-ux-design.md`](07-ui-ux-design.md).

## 11. Testing strategy

See [`09-testing-strategy.md`](09-testing-strategy.md).

## 12. Deployment

See [`11-deployment.md`](11-deployment.md) and
[`12-operations.md`](12-operations.md).

## 13. Contributing

See [`CONTRIBUTING.md`](../CONTRIBUTING.md) and [`AGENTS.md`](../AGENTS.md).

## 14. License

See [LICENSE](../LICENSE) (MIT).
