# OpenDeck — root Makefile
#
#   make dev      run open-deck-server locally (debug build)
#   make dev-rel  run open-deck-server locally (release build)
#   make dev-web  server + web dashboard dev servers together
#   make build    cargo build --release -p open-deck-server
#   make test     cargo test --workspace
#   make lint     cargo fmt --check + clippy --workspace
#
#   make web      build the web UI (packages/apps/cross/tauri/mobile) and copy dist/ into crates/open-deck-server/web
#
# Server flags: --port (default 47821), --fps, --quality, --max-width,
# --bind, --token, --actions, --tls-port (HTTPS, default port+1 — always on,
# needed for iOS Screen Wake Lock). The web UI is served at
# http://localhost:47821/ and https://localhost:47822/

PORT ?= 47821

.PHONY: dev dev-rel dev-web build test lint web

dev: ## Start the companion server locally (debug)
	cargo run -p open-deck-server -- --port $(PORT)

dev-rel: ## Start the companion server locally (release)
	cargo run --release -p open-deck-server -- --port $(PORT)

dev-web: ## Server + web dashboard together (fixed dev token)
	(cargo run -p open-deck-server -- --port $(PORT) --token dev) & \
	trap 'kill %1' INT TERM EXIT; \
	VITE_TOKEN=dev pnpm --filter @open.deck/mobile-tauri dev

build: ## Release-build the server
	cargo build --release -p open-deck-server

test: ## Run workspace tests (open-deck-core + open-deck-server)
	cargo test --workspace

lint: ## Format check + clippy for the workspace
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings

web: ## Build packages/apps/cross/tauri/mobile (Vite) and copy dist/ into crates/open-deck-server/web
	pnpm install
	pnpm --filter @open.deck/mobile-tauri build
	rm -rf crates/open-deck-server/web && cp -r packages/apps/cross/tauri/mobile/dist crates/open-deck-server/web
