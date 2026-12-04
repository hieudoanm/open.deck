# AGENTS.md — assets

## Structure

- `branding/svg/*.svg` are the canonical logo/OG sources. `branding/png/`
  is generated output — never edit PNGs directly.

## Commands

```bash
./assets/svg-to-png.sh            # regenerate PNGs (requires rsvg-convert)
./assets/sync-assets.sh           # copy branding into packages/landing/public/
```

## Conventions

- `logo.svg` is 512x512; `og.svg` is 1200x630 (GitHub OG standard).
- Brand colors: primary blue `#2563eb`/`#3b82f6`/`#1d4ed8` (matches landing
  `--color-primary`), accent amber `#fbbf24` for the "active" deck cell,
  OG background `#0f172a`, OG accent text `#93c5fd`.
- The logo mark is a 3x3 rounded-square "deck" grid on a blue gradient
  badge — keep cell opacity variance and the amber center cell.
- Keep the font stack quote-free: `Inter, system-ui, sans-serif` — some SVG
  renderers fail on quoted family names.
- `og.svg` must stay self-contained (inline `<defs>` gradients, no external
  refs) so `rsvg-convert` and social scrapers can render it.

## Validation

Regenerated PNGs committed alongside the SVG change; landing assets in sync
after `sync-assets.sh`.

## Brand mark

- The logo/favicon glyph must come from a **`react-icons/pi` (Phosphor) icon
  SVG** — the same icon set the landing page uses — not a hand-drawn path.
  Keep the existing background/stroke styling when swapping glyphs.
