# Demo: pre-configured build (slice 13)

A branded build carries its own name, icon, app id and platform repo, so first launch skips URL
entry. Run it in the real app.

## Setup

```sh
rm -rf /tmp/pharos-demo && cp -R examples/platform-repo /tmp/pharos-demo
cd /tmp/pharos-demo && git init -q -b main && git add -A && git commit -qm demo && cd -
rm -rf /tmp/pharos-other && cp -R /tmp/pharos-demo /tmp/pharos-other
```

The example brand has its own app id (`io.pharos.example`), so it starts with empty data even if
plain Pharos is already connected.

## First launch

1. `npm run dev:branded -- branding/example`. Expected: the script prints
   `branding: Example Platform (io.pharos.example) …`; the window is titled **Example Platform**.
2. Expected: the screen heading is **Example Platform**, then "Your platform team set this app up
   to use:" with `/tmp/pharos-demo` (main), a **Connect** button and a "Use a different repo…"
   link. There is no URL field.
3. Click **Connect**. Expected: "Cloning…", then the app opens on the first sync review; approve it
   and the dashboards show.

## Switching and coming back

1. **Settings → Disconnect…** (keep settings). Expected: back on the **Example Platform** one-click
   screen.
2. Click **Use a different repo…**. Expected: today's URL/branch form, URL empty. Enter
   `/tmp/pharos-other` and connect. Expected: it connects to that repo.
3. **Settings → Disconnect…** again. Expected: the form opens pre-filled with `/tmp/pharos-other`
   (you came from another repo), and the heading is "Connect your platform repo".
4. Click **Use the built-in repo**. Expected: the **Example Platform** one-click screen again.

## Errors

1. Quit the app. `mv /tmp/pharos-demo /tmp/pharos-demo.off`, disconnect if connected, and relaunch
   with step 1 of First launch. Click **Connect**. Expected: "git could not clone the repository"
   with git's message and the hint; **Connect** is enabled again.
2. `mv /tmp/pharos-demo.off /tmp/pharos-demo` and click **Connect**. Expected: it connects.
3. Quit. `echo '{"url":"/tmp/x","branch":"-x"}' > /tmp/bad-platform.json`, then
   `PHAROS_PLATFORM_CONFIG=/tmp/bad-platform.json cargo build -p pharos`. Expected: the build fails
   with `PHAROS_PLATFORM_CONFIG /tmp/bad-platform.json: branch \`-x\` is not a valid branch name`.

## Unbranded still works

1. `npm run dev`. Expected: window titled **Pharos**; plain Pharos's own data (if it was connected
   before, it still is, and its secrets still resolve). If not connected, the familiar
   "Connect your platform repo" form with a URL field.

## Optional: package it

1. `npm run build:branded -- branding/example`. Expected: `src-tauri/target/release/bundle/macos/Example Platform.app`
   with the orange ring icon; launching it shows the one-click screen.
