# 02 — Features

| Feature          | Surface                                   | Description                            |
| ---------------- | ----------------------------------------- | -------------------------------------- |
| Screen streaming | server                                    | JPEG frames over WS, fps/quality flags |
| Input injection  | server                                    | Touch/mouse/keyboard/text via enigo    |
| Capture          | server                                    | `xcap` screen capture                  |
| Pairing          | server + clients                          | Token auth + QR rendering              |
| Web client       | packages/apps/mobile/web                  | React+Vite remote UI                   |
| Mobile apps      | packages/apps/mobile/native/{ios,android} | Native + Tauri-wrapped                 |
| Desktop comps    | packages/apps/desktop/*                   | macOS/Linux/Windows/web lifecycle mgmt |
| TLS mode         | server                                    | `tls_port` links, `--tls-only`         |
| Landing          | packages/landing                          | Next.js site → GitHub Pages            |
