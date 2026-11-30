# Demo — Slice 11: Refresh scheduler (T-028)

Widgets with `spec.refresh` re-run on their own on the visible dashboard, one at a time. Every runnable
widget shows when it last ran and has a Refresh button.

## Setup

```sh
rm -rf ~/Library/Application\ Support/io.pharos.desktop
rm -rf /tmp/platform && cp -r examples/platform-repo /tmp/platform
git -C /tmp/platform init -q -b main && git -C /tmp/platform add -A && git -C /tmp/platform commit -qm init
npm run dev
```

Connect `/tmp/platform` (branch `main`) and **Approve and apply** the first review, as in
[02-sync.md](02-sync.md) steps 5-9. Set any inputs/secrets the widgets ask for in Settings.

## Refreshing on its own

1. Open the dashboard with **k8s-context** (`refresh: 30s`). Its header reads "updated just now" and has **Refresh**.
2. Wait about 30s: the widget re-runs without a skeleton flash, and the label goes back to "updated just now".
   Widgets without `refresh` (or with `5m`) do not re-run in that time.
3. Click **Refresh** on any widget: it re-runs now, and the button is disabled while it runs.

## Pauses

4. Put a personal dashboard with k8s-context in **Edit** mode and wait over a minute: nothing re-runs. Click
   **Done**: one catch-up run follows within a second.
5. Switch to another app for more than a minute, then come back: one catch-up run, not a burst.
6. Minimise the window (or switch Spaces) for a minute: same.
7. Open **Settings**, wait, go back: the dashboard re-mounts and runs once.

## Sync now and backoff

8. Click **Sync now**: every widget re-runs and its "updated" label resets.
9. In `/tmp/platform`, point k8s-context's executable at a program that fails (e.g. `false`), commit, **Sync now**
   and approve. The error state shows, and the re-runs space out (60s, 120s, … up to 10 min).
10. Lint: set `refresh: 10s` in a widget and run `cargo run -p pharos-cli -- lint /tmp/platform`: it reports
    `refresh-too-short` and Sync now shows the review blocked by the error.

## Clean up

```sh
rm -rf /tmp/platform
```

The timing rules are covered by `npm test -w app` (refresh.test.ts, Dashboards refresh). The run in the
real app is for you to do.
