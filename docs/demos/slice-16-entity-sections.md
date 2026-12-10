# Demo: entity sections, Customize, presets (slice 16)

Platform teams add sections to entity pages; each developer chooses what they see, and only what's
on runs. Run it in the real app (`npm run dev`), once in light and once in dark (Settings →
Appearance).

## Setup

```sh
cargo run -q -p pharos-cli -- lint examples/platform-repo
```

Expected: `19 widgets, 3 dashboards, 11 catalog files, 1 entity page: 0 errors, 0 warnings`.

```sh
rm -rf /tmp/pharos-demo && cp -R examples/platform-repo /tmp/pharos-demo
cd /tmp/pharos-demo && git init -q -b main && git add -A && git commit -qm demo && cd -
```

1. Connect the app to `/tmp/pharos-demo` (Settings → Disconnect… first if you're connected).
2. The sync review lists the new widgets to approve. It also says "3 widgets used only by entity
   sections you haven't turned on: you'll be asked when you turn one on", naming entity-cost,
   entity-incidents and entity-logs. Approve and apply.
3. **Settings → Your team:** choose **payments-team**.

## Developer view

1. Catalog → Components → **Payment Service**. Expected:
   - the header shows a *your team* chip and a **Customize** button with **4 on**;
   - below About and Ownership & relations there are CI/CD (7 wide) and Kubernetes (5 wide) on
     one row, then Docs (7) and Provided APIs (5) on the next;
   - CI/CD shows **Needs setup** until you set `GITLAB_TOKEN` in Settings, and Kubernetes fails
     without a cluster; both are expected;
   - Docs renders `docs/components/payment-service.md`.
2. Hover **Customize**. The tooltip reads "Your team owns this: showing your my team's components
   view".
3. Click **Customize**. The drawer "Customize this page" opens, and the page makes room at 1280px
   and wider. Expected:
   - **Developer** is selected under Start from a preset;
   - *Components my team owns* is selected under Apply to;
   - **Cost** is greyed out with "Not available: add the `acme.dev/cost-center` annotation to this
     component";
   - the footer reads "4 optional sections on · 2 make calls or run commands" (CI/CD and
     Kubernetes; Docs and Provided APIs only read files) and ends "2 available sections are off."
     (Logs and Incidents).

## On-call, and approving a section inline

1. Choose **On-call**. The cards become Kubernetes, Logs and Incidents. Logs and Incidents show
   **Needs approval** because they weren't asked about at sync.
2. On Incidents, the card says "This widget now wants to:" and "Call `https://api.pagerduty.com`".
   Click **Approve**. The section then shows **Needs setup** for `PAGERDUTY_TOKEN`; set it in
   Settings to make it run.

## Another team's component

1. Open **Notification Service** (owned by platform-team). Expected: no *your team* chip, and
   Customize shows *Other teams' components*.
2. Choose **Ownership** and close the drawer. Expected: only the baseline, plus the dashed hint "Only
   the baseline is shown. Nothing else runs for this component." with a **Customize** button.
   Nothing runs.
3. Go back to Payment Service. It still shows the On-call view, because your team's scope is
   separate.

## An exception for one component

1. On Payment Service, open Customize and choose **Only Payment Service**. Turn **Docs** on. The
   tooltip now reads "Showing your view for Payment Service only".
2. Open **Ledger** (also payments-team). It has no Docs card, because the exception is for payment-service only.
3. Back on Payment Service, choose **Components my team owns** again. The exception is deleted
   and Docs is gone.

## A section added by the platform team

1. In `/tmp/pharos-demo`, add a section to `entity-pages/component.yaml`:

   ```yaml
       - { id: runbook, title: Runbook, group: Docs & API, widget: entity-docs, width: 12 }
   ```

   Commit, then click **Sync now** in the app.
2. Open Customize on Payment Service. **Runbook** shows a **New** badge. Close and reopen the
   drawer, and the badge is gone.

## Keyboard only

1. Tab to **Customize** and press Enter. Focus moves to the drawer heading.
2. Tab into the presets. Arrow keys move between them without applying. Space applies one.
3. Tab to a section switch and press Space. The switch stays focused while it saves.
4. Press Escape. The drawer closes and focus returns to **Customize**.

## Layout

1. Turn sections on and off. Cards always fill their rows: no half-empty rows.
2. Narrow the window below 900px. Sections become one column and the drawer overlays the page.
