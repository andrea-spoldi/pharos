# Demo: Night Beam app icon + theme-aware logo (T-041)

Run in the real app on macOS. The app icon is always Night Beam; the in-app logo is Daylight in
the light theme and Night Beam in the dark theme (D-061).

## App icon

1. `npm run tauri build` (or `npm run dev` for the Dock icon only). Expected: the Dock shows the
   glossy Night Beam tile, in both macOS light and dark mode.
2. In Finder, open `src-tauri/target/release/bundle/macos/`. Expected: Pharos.app shows Night Beam
   in icon view, in **list view** (16px) and in **Get Info** (32px): the small render, a larger
   mark without stars, not a blurred shrink of the big one.
3. `iconutil -c iconset src-tauri/icons/icon.icns -o /tmp/check.iconset && ls /tmp/check.iconset`.
   Expected: ten entries, including `icon_16x16.png` and `icon_32x32.png`.

## In-app logo follows the theme

Set macOS to **dark** mode, connect to any platform repo, then in **Settings → Appearance**:

1. **Light**. Expected: the sidebar logo beside the platform title is Daylight (light tile).
2. **Dark**. Expected: Night Beam (navy tile), drawn in full (glows and gradients visible).
3. **System**. Expected: Night Beam (the OS is dark). Switch macOS to light mode. Expected: the
   logo turns Daylight without reloading.
4. Press **⌘\\** for the rail. Expected: the logo alone, centred above the monograms.
5. Narrow the window below 900px. Expected: the top bar's menu button leads with the same logo,
   following the theme.

## Unchanged

1. The browser-tab favicon and any one-colour mark stay the flat Signal Blue Beam.
2. The README header on GitHub shows the Daylight hero in light mode and Night Beam in dark mode.
3. Upload `docs/assets/social-preview.png` in GitHub **Settings → General → Social preview**
   (manual).
