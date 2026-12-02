# 08 — Tech Stack

| Layer      | Technology                                                        |
| ---------- | ----------------------------------------------------------------- |
| Server     | Rust, Axum, WebSocket, `xcap` capture, `enigo` input              |
| Web client | TypeScript, React, Vite                                           |
| Mobile     | Tauri (wraps web UI) + native iOS SwiftUI, Android Kotlin/Compose |
| Desktop    | macOS SwiftUI, Linux GTK4/libadwaita, Windows WinUI 3, web/Tauri  |
| Landing    | Next.js static export → GitHub Pages                              |
| Monorepo   | pnpm + Turborepo + Cargo                                          |
| CI         | GitHub Actions; per-platform build jobs                           |
