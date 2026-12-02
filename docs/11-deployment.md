# 11 — Deployment

- **Server:** release binaries via CI → GitHub Releases; runs locally on
  the host PC (no server deployment).
- **Clients:** packages/apps/mobile/desktop apps via platform stores or release
  artifacts; web client is embedded in the server binary.
- **Landing:** `packages/landing` static export → GitHub Pages.
- **No cloud:** nothing is deployed server-side beyond static Pages.
