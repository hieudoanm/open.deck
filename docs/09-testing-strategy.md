# 09 — Testing Strategy

- **Server** — `cargo fmt --all -- --check`, `cargo clippy --all-targets
-- -D warnings`, `cargo test` in `server/`.
- **Web UI** — `cd mobile/web && pnpm install && pnpm build`; `make web`
  copies `dist/` → `server/web/`.
- **Protocol** — `server/README.md` spec ↔ `protocol.rs` parity is the
  contract under test.
- **Platform builds** — per-component verification commands in
  `AGENTS.md` (xcodebuild, gradlew, dotnet, GTK4 cargo).
- **Acceptance:** server streams + accepts input on LAN; clients connect
  with a valid token and are rejected without one.
