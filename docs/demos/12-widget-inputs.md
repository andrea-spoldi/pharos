# Demo — Slice 12: Widget input setup (T-031)

Inputs are now provided where the widget is placed:
- **About you** after the first Approve and apply
- in-card setup (**Needs setup**) on your own dashboards
- an **Inputs** link in edit mode
- a copied template value shown read-only, with **Replace**

Run on macOS (WebKit), once in light and once in dark (Settings, Appearance).

## Setup

```sh
rm -rf ~/Library/Application\ Support/io.pharos.desktop
rm -rf /tmp/platform && cp -r examples/platform-repo /tmp/platform
git -C /tmp/platform init -q -b main && git -C /tmp/platform add -A && git -C /tmp/platform commit -qm init
cargo run -q -p pharos-cli -- lint /tmp/platform    # 0 errors, 0 warnings
npm run dev
```

Connect `/tmp/platform` (branch `main`).

## First run: About you

1. Review the widgets and **Approve and apply**.
2. An **About you** panel appears before the dashboards. It lists the platform's inputs (required
   first) and secrets. Set **Team** to `payments-team` and **Continue**. Pressing **Continue** with
   fields empty also works: those widgets then show **Needs setup**.
3. Trigger **Sync now** later: About you does not show again. Disconnect and reconnect: it does.

## Inferred values on a platform dashboard

4. Open **Cluster**. **Pods** lists the pods of the `payments-team` namespace (your team), not `default`.
   The dashboard is read-only: no Inputs link and no form on the card.

4b. Scroll to the GitHub row on **Home**: **My Pull Requests** and **My Workflow Runs**, which lists runs of
   `acme/payments-team` through `gh run list`. It needs `gh auth login`. In your own dashboard, **Add widget** →
   **My Workflow Runs** asks for a repository in the card; type one you can read.

## Your own dashboard: in-card setup

5. Create a dashboard (for example **Scratch**) and **Add widget**: **Pods on Cluster**.
6. The card shows **Needs setup** with a **Namespace** field inside it. Type `default` and **Save**:
   the card runs and lists pods.
7. Add **Pods** a second time and set **Namespace** to `kube-system`. The two cards keep separate
   values.
8. A value with `{{` in it is refused with an in-app message. A path-like value
   (`a/b`) is accepted as plain text.

## Inputs in edit mode

9. Click **Edit** on Scratch. Each card whose widget declares inputs has an **Inputs** link next to
   Rename and Remove. Open it on the first Pods, change **Namespace**, **Save**: the card re-runs
   with the new namespace. Only the changed field is sent.

## A copied template

10. Open **Home** (a platform dashboard) and **Duplicate**, then open **my-pipelines** in the copy and
    **Edit**, then **Inputs**. The project value shows as read-only text (a template such as
    `acme%2F{{ user.team }}`) with **Replace**. Leave it alone and **Save**: nothing is sent.
    **Replace** it with a plain value, **Save**: the typed value now wins.

## Clean up

```sh
rm -rf /tmp/platform
```

The engine and lint behaviour is covered by `cargo test` and `npm test -w app`; this script is for the real app, in both themes.
