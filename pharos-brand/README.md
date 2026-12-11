# Pharos — brand marks (The Beam)

The mark: a lamp (source) with two light-shafts fanning upward; the gap between
them reads as the tower. The geometry is the same everywhere; only materials change.

## Three materials (D-061)
- **Night Beam** (glossy, dark): the **app icon**, always (Dock, Finder, bundle). Also the in-app
  logo in the dark theme.
- **Daylight**: the in-app logo in the light theme.
- **Flat Beam** (Signal Blue #2f5bd3 light / #6b8cff dark, `currentColor`): one-colour uses —
  favicon, `PharosMark`, wordmark lockups. No glow in the mark itself; the glow is a UI
  treatment (the `--beam` token).

## Vector masters
- `pharos-icon.svg`          Night Beam app icon, macOS 1024 grid (use at ≥48px)
- `pharos-icon-small.svg`    Night Beam small-size render (≤32px): no stars or bloom, lighter
                               sheen, larger mark
- `pharos-icon-daylight.svg` Daylight variant
- `pharos-mark.svg`          the flat mark alone, `fill: currentColor`
- `favicon.svg`              flat mark, adapts to light/dark tab bars (`app/public/favicon.svg`)

The in-app logos are `app/src/assets/brand-day.svg` and `brand-night.svg`, shown by
`BrandIcon` (two `<img>` toggled by the theme selectors; see `app/DESIGN.md` → Brand).

## App icons (Tauri)
`src-tauri/icons/` holds `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico`
(copies are in `icons/` here) and `icon.icns`, built with Apple's tool from the iconset:

    iconutil -c icns pharos-brand/Pharos.iconset -o src-tauri/icons/icon.icns

**Don't run `tauri icon` on `icon-source.png`.** It would shrink the 1024 render for every size;
at 32px and below these files use the separate small-size render, which `tauri icon` would
throw away. (Branded builds, `branding/`, still use `tauri icon` on their own image.)

## Files
- `icon-source.png`          1024 Night Beam render
- `Pharos.iconset/`          16–512@2x PNGs for `iconutil` (small sizes from the small render)
- `icons/`                   the Tauri PNGs + `icon.ico`
- `night-beam-preview.png`   overview of the icon at all sizes
- `mark-16/32/48/512.png`, `contact-sheet.png`  the flat mark at small sizes

README hero images: `docs/assets/hero-light.svg` (Daylight) and `hero-dark.svg` (Night Beam).
GitHub social preview: source `docs/assets/social-preview.svg`; upload `social-preview.png` in
Settings → General → Social preview.
