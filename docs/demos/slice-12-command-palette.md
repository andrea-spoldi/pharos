# Demo: command palette (slice 12)

⌘K (Ctrl+K on Linux) jumps to a service's entity page without browsing the catalog; dashboards and
a few app actions come along. Run it in the real app (`npm run dev`), once in light and once in
dark.

## Setup

```sh
rm -rf /tmp/pharos-demo && cp -R examples/platform-repo /tmp/pharos-demo
cd /tmp/pharos-demo && git init -q -b main && git add -A && git commit -qm demo && cd -
```

1. Connect the app to `/tmp/pharos-demo` (Settings → Disconnect… first if you're connected) and
   approve the first sync.
2. **Settings → Your team:** choose **payments-team**.

## Jump to a service

1. On any dashboard press **⌘K**. Expected: a search box near the top of the window, focused and
   empty, listing the actions (Sync now, Refresh all, New dashboard, Settings, Toggle sidebar,
   Theme: Light / Dark / System). No recent pages yet.
2. Type `pay`. Expected: **Payment Service** first, tagged *yours* and *Component*; the
   `payments-team` group appears lower, as *Team*.
3. Press **Enter**. Expected: the Payment Service entity page opens and the palette closes.
4. Press **⌘K** again. Expected: **Payment Service** is listed first with a *recent* tag, before
   the actions.
5. Open **Notification Service** from the catalog (not via the palette), then press ⌘K. Expected:
   Notification Service first, then Payment Service — any visit counts as recent. Notification
   Service has no *yours* tag (platform-team owns it).
6. Type `pmtsvc`. Expected: Payment Service still matches (letters in order).
7. Type `zzzz`. Expected: "No matches"; Enter does nothing. Press **Esc**: the palette closes and
   focus returns where it was.

## Actions

1. ⌘K → `theme: dark` → Enter. Expected: the app switches to dark (Settings → Appearance shows
   Dark).
2. ⌘K → `refresh all` → Enter on a dashboard. Expected: every widget on it re-runs (their
   "updated" labels reset), without a git fetch.
3. ⌘K → `new dashboard` → Enter. Expected: the New dashboard dialog; create one and it opens.
4. ⌘K → `toggle sidebar` → Enter. Expected: the sidebar switches between open and rail.

## Guards

1. Click into a text field (e.g. the New dashboard title, or a Settings input) and press ⌘K.
   Expected: nothing opens.
2. With the New dashboard dialog open, press ⌘K. Expected: nothing opens.
3. Disconnect and reconnect a different repo (or another branch): the recent list is per repo
   URL, so pages from the first repo don't show.
