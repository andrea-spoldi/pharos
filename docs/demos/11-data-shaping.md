# Demo — Slice 11: Data shaping + starter pack (T-030)

The example repo now ships a starter pack that uses every slice-11 feature:
- `rows` (k8s-context, pods)
- `kv` (k8s-context, aws-identity)
- `refresh` (my-pipelines, k8s-context, pods)
- markdown from a file (announcements)
- optional command arguments (aws-identity, D-045)

Run on macOS (WebKit), once in light and once in dark (Settings, Appearance).

## Setup

```sh
rm -rf ~/Library/Application\ Support/io.pharos.desktop
rm -rf /tmp/platform && cp -r examples/platform-repo /tmp/platform
git -C /tmp/platform init -q -b main && git -C /tmp/platform add -A && git -C /tmp/platform commit -qm init
cargo run -q -p pharos-cli -- lint /tmp/platform    # 11 widgets, 3 dashboards: 0 errors, 0 warnings
npm run dev
```

Connect `/tmp/platform` (branch `main`).

## First sync and consent

1. The review lists the eleven widgets, the dashboards cluster, home and teams, and per widget
   what it may do. Examples: `kubectl` for k8s-context and pods, `aws` for aws-identity,
   `gh` for my-pull-requests, `https://gitlab.com` for the GitLab widgets, and
   `docs/announcements.md` for announcements. **Approve and apply**.

## Home

2. **Announcements** renders `docs/announcements.md`: three headed entries (a deprecation with a
   date, a golden path, a maintenance window), with inline code and bold text.
3. **Kubernetes Context** is a kv card: Context, Cluster, Namespace, User from your kubeconfig.
4. **AWS Identity** is a kv card: Account, Arn, User ID.
   - With no AWS profile in Settings, the CLI runs without `--profile`.
   - Set **AWS profile** in Settings to a profile you have and go back: the card shows that
     profile's identity.
   - With an expired SSO session, the card shows the CLI's stderr ("The command failed").
5. **Service Catalog** is the widest table, with Description and Runbook columns.
6. **My Merge Requests** and **My Pipelines** show **Needs setup** until `GITLAB_TOKEN` (and your
   team, for pipelines) is set in Settings. Then they load.

## Refresh

7. Watch **My Pipelines** (`refresh: 1m`) or **Kubernetes Context** (30s). The "updated … ago" label
   moves, and each widget re-runs on its own without a skeleton flash.
8. Hide the window (Cmd+H) for over a minute, then bring it back: one catch-up run, not a burst.

## Cluster and Team Directory

9. **Cluster**: **Pods** lists `default` namespace pods (Pod, Phase, Node) from `kubectl get pods -o json`
   through `rows: items`.
10. **Team Directory** is on no platform dashboard since T-047 (Catalog › Teams covers teams). Create
    a dashboard of your own, add **Team Directory** to it: it lists Team, Slack, On-call, Lead.

## A rows typo

11. In `/tmp/platform/widgets/pods/widget.yaml` change `rows: items` to `rows: itemz`, commit, and
    click **Sync now** (no consent needed: rows never changes permissions). On Cluster, Pods shows
    **Could not read the data**, and *Details* says `` `rows: itemz` matched nothing in the output ``.
    Revert, commit, Sync now: the table is back.

## Clean up

```sh
rm -rf /tmp/platform
```

The engine and lint behaviour is covered by `cargo test`; this script is for the real app, in both themes.
