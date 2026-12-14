# Pharos

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/hero-light.svg">
    <img alt="Pharos — a lighthouse for your platform. A local developer portal; git is the control plane." src="docs/assets/hero-light.svg" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/andrea-spoldi/pharos/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/andrea-spoldi/pharos/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Linux-2f5bd3">
  <img alt="Built with Tauri 2" src="https://img.shields.io/badge/Tauri-2-2f5bd3">
  <img alt="Status" src="https://img.shields.io/badge/status-alpha-5a6473">
</p>

<p align="center">
  <b>Backstage-style developer experience, without running Backstage.</b><br>
  Your platform team keeps one git repo of widgets, dashboards and catalog YAML.<br>
  Pharos clones it, validates it, asks each developer to approve what widgets may do, and renders it — locally, with their own credentials.
</p>

<p align="center">
  <a href="#2-setup">Get started</a> ·
  <a href="#5-walkthrough">Walkthrough</a> ·
  <a href="#6-how-trust-works">How trust works</a> ·
  <a href="docs/restart-plan.md">Design</a>
</p>

---

A desktop "internal developer portal" that runs on the developer's machine. A platform
team keeps one git repo of widgets, dashboards and catalog YAML; the app clones it,
validates it, asks the developer to approve what the widgets may do, and shows the result.
No server: git is both the control plane and the data plane.

```
 Platform team                          Developer laptop
 ─────────────                          ─────────────────────────────────────
 platform repo (git)  ── git fetch ──▶  Pharos app
  ├─ pharos.yaml                         ├─ clones the repo into app data
  ├─ widgets/*/widget.yaml                ├─ lints it and shows what changed
  ├─ dashboards/*.yaml                    ├─ asks consent for capabilities
  └─ catalog/**/*.yaml                    └─ renders dashboards, runs widgets
 CI: `pharos lint` on every PR
```

Built with Tauri 2 (Rust) and SolidJS. Design and rationale: [`docs/restart-plan.md`](docs/restart-plan.md).
Platform teams: [the catalog](docs/catalog.md) and [entity pages](docs/entity-pages.md).

## Status

| Slice | What | State |
|---|---|---|
| 0 | Scaffold, typed IPC, strict CSP, CI | done |
| 1 | Manifest crate + `pharos lint` | done |
| 2 | Onboarding, sync, capability consent, widget list, Sync now + changelog | done (demo below) |
| 3 | File executor + table/list/card views | done ([demo](docs/demos/03-file-executor.md)) |
| 4 | Platform dashboards: tabs, 12-column grid, shared widget states, markdown | done ([demo](docs/demos/04-dashboards.md)) |
| 5 | Settings: platform inputs, keyring secrets, repo connection | done ([demo](docs/demos/05-settings.md)) |
| 6 | HTTP executor: templated url/headers, keyring secrets, approved hosts only | done ([demo](docs/demos/06-http.md)) |
| 7+ | command executor, user dashboards, … | planned |

**File** and **http** widgets run; command widgets show *Not available yet*. **Sync now**
re-runs every widget.

---

## 1. Prerequisites

| Tool | Version | Notes |
|---|---|---|
| macOS or Linux | — | Windows is out of scope for v1 |
| Rust | stable, ≥ 1.85, with `clippy` and `rustfmt` | `rustup component add clippy rustfmt` |
| Node.js | 24 (what CI uses) | npm ships with it |
| git | any recent version | the app uses the system `git`, with your SSH agent and credential helpers |

**macOS:** install the Xcode command line tools (`xcode-select --install`), which also
provide git.

**Linux (Debian/Ubuntu):** Tauri needs WebKitGTK and friends:

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev
```

## 2. Setup

```sh
git clone <this repo> pharos && cd pharos
npm install                 # root (Tauri CLI) + the app workspace
npm run build -w app        # once: `cargo test` embeds app/dist via tauri::generate_context!
cargo test                  # all Rust tests; also regenerates app/src/bindings.ts
npm run dev                 # starts Vite + the Tauri window (first build takes a few minutes)
```

`npm run dev` opens a window titled **Pharos**. On a fresh install it shows
**Connect your platform repo**.

## 3. Everyday commands

| Command | Does |
|---|---|
| `npm run dev` | Run the app with hot reload (`tauri dev`) |
| `cargo test` | Rust tests; regenerates `app/src/bindings.ts` from the Tauri commands |
| `cargo clippy --all-targets` | Rust lint (all clippy warnings are errors) |
| `cargo fmt --all` | Format Rust |
| `npm test -w app` | Frontend tests (vitest) |
| `npm run typecheck -w app` | `tsc --noEmit` |
| `npm run check` | Typecheck + frontend tests |
| `cargo run -p pharos-cli -- lint <repo> [--format json]` | Validate a platform repo, as platform CI would |
| `INSTA_UPDATE=always cargo test -p pharos-manifest` | Accept lint snapshot changes, then review `git diff` |
| `npm run dev:branded -- branding/<brand>` | Run the app as a branded build (name, icon, built-in repo) |
| `npm run build:branded -- branding/<brand>` | Package a branded build; see `branding/README.md` |
| `npm run test:scripts` | Tests for the build scripts in `scripts/` |

CI (`.github/workflows/ci.yml`) runs all of the above on macOS and Ubuntu and fails if
`app/src/bindings.ts` differs from what `cargo test` generates. Never edit that file by hand.

## 4. Repository layout

```
app/                        SolidJS frontend
  src/bindings.ts           generated by tauri-specta (do not edit)
  src/ipc.ts                unwraps typed command results into IpcError
  src/screens/              Onboarding, Home
  src/components/           SyncReview (changelog + consent), WidgetList
src-tauri/                  Tauri shell; src/commands.rs is the whole IPC surface
crates/pharos-manifest/    kinds, parsing, validation, capability derivation (no Tauri)
crates/pharos-engine/      git sync, SQLite state, plan → consent → apply (no Tauri)
crates/pharos-cli/         `pharos lint`
examples/platform-repo/     a complete platform repo used by tests and the demo
branding/                   branded-build folders (name, icon, app id, built-in repo); scripts/ builds them
docs/demos/                 per-slice acceptance scripts
SESSIONS.md                 backlog, decisions (D-001…), session log
```

---

## 5. Walkthrough

The demo plays both roles: the **platform team** writing and linting the repo, and a
**developer** connecting to it in the app. It takes about 10 minutes. Paths below use
`/tmp/platform` as the platform repo; any directory works.

### 5.1 The platform repo and `pharos lint`

`examples/platform-repo` is what a platform team would maintain:

```
pharos.yaml                  kind: Platform (inputs incl. an optional AWS profile, secrets)
widgets/welcome              static markdown, no data source
widgets/announcements        renders docs/announcements.md (markdown from a file)
widgets/service-catalog      reads catalog/services/*.yaml into a table
widgets/team-directory       reads catalog/teams/*.yaml into a table
widgets/k8s-context          runs `kubectl config view` → kv card (rows: contexts)
widgets/aws-identity         runs `aws sts get-caller-identity` → kv card
widgets/pods                 runs `kubectl get pods` → table (rows: items)
widgets/my-pull-requests     runs `gh search prs` → table
widgets/my-workflow-runs     runs `gh run list` → table (GitHub twin of my-pipelines)
widgets/my-merge-requests    calls the GitLab API → table
widgets/my-pipelines         calls the GitLab API → table, refreshes every minute
widgets/on-call-overview     a composite: service-catalog next to k8s-context
dashboards/                  home, cluster (12-column grid)
catalog/services, catalog/teams, docs/announcements.md   data as files
```

1. Lint it:

   ```sh
   cargo run -q -p pharos-cli -- lint examples/platform-repo
   ```

   → `19 widgets, 2 dashboards, 11 catalog files, 1 entity page: 0 errors, 0 warnings`, followed by the
   **capability summary**, which is what developers will be asked to approve: for
   example `k8s-context` and `pods` run `kubectl`, `aws-identity` runs `aws`,
   `my-pipelines` calls `https://gitlab.com`, and `service-catalog` reads
   `catalog/services`. Nobody declares these by hand; they are derived from each widget's
   `spec.source`.

2. Break it in a copy:

   ```sh
   rm -rf /tmp/broken && cp -r examples/platform-repo /tmp/broken
   sed -i '' 's#../../catalog/services/#../../../../etc#' /tmp/broken/widgets/service-catalog/widget.yaml
   cargo run -q -p pharos-cli -- lint /tmp/broken; echo "exit $?"
   ```

   → `error: widgets/service-catalog/widget.yaml: spec.source.path: `../../../../etc`: path escapes the repository root [path-escape]`
   and `exit 1`. `--format json` prints the same finding for tooling.
   (On Linux, use `sed -i` without the `''`.)

### 5.2 Prepare a repo for the app

The app clones from a URL or a local path. Make a local git repo from the example, and
start from a fresh app state:

```sh
rm -rf /tmp/platform && cp -r examples/platform-repo /tmp/platform
git -C /tmp/platform init -q -b main
git -C /tmp/platform add -A && git -C /tmp/platform commit -qm init

# Dev builds keep their state here (Linux: ~/.local/share/io.pharos.desktop)
rm -rf ~/Library/Application\ Support/io.pharos.desktop

npm run dev
```

### 5.3 Onboarding

1. The window shows **Connect your platform repo**, then `✓ git version …` once the
   app has found git. The branch field says `main`; **Connect** stays disabled until a URL
   is typed. (Without git on `PATH` you get **git was not found** with install
   instructions and a **Check again** button.)
2. Type `/tmp/nope` → **Connect** → **git could not clone the repository**, showing
   git's own message (`repository '/tmp/nope' does not exist`) and a hint about SSH host
   keys. The form is usable again.
3. Type `ext::sh -c touch% /tmp/pwned` → **Connect** → `transport 'ext' not allowed`.
   `ls /tmp/pwned` confirms nothing ran: git may only use `file`, `git`, `http(s)` and
   `ssh`.
4. Type `/tmp/platform` with branch `-x` → **That branch name isn't valid**.
5. Set the branch back to `main` → **Connect**. The button reads **Cloning…**, then the
   app moves on to the review. `~/…` paths work as well; they are expanded before git
   sees them.

### 5.4 First sync: review and consent

6. **Review the platform repo** shows:
   - `Widgets: added` the eleven starter widgets, from announcements to welcome
   - `Dashboards: added cluster, home, teams`, and `Platform settings changed`
   - **What these widgets can do on your machine**, per widget: for example k8s-context
     *Run* `kubectl`, aws-identity *Run* `aws`, my-pipelines *Call* `https://gitlab.com`,
     service-catalog *Read* `catalog/services`
7. **Discard** → *Nothing from the platform repo is applied yet.* → **Review the repo**
   brings the same review back. Quitting and relaunching also skips onboarding and
   comes back to this review, because nothing has been applied yet.
8. **Approve and apply** → the sidebar lists *Home*, *Cluster* and *Teams* under Platform,
   and Home opens. Widgets that need a token or your team show **Needs setup** with a
   link to Settings; the others run.

### 5.5 Later syncs: Sync now and the changelog

Keep the app open and edit `/tmp/platform` from a terminal between steps, as the
platform team would by merging to `main`.

9. **Sync now** with nothing changed → *Already up to date.*
10. A change that doesn't touch capabilities is applied without asking:

    ```sh
    sed -i '' 's/title: Welcome/title: Hello/' /tmp/platform/widgets/welcome/widget.yaml
    git -C /tmp/platform commit -qam retitle
    ```

    **Sync now** → no review; a **Synced to `<sha>`** changelog says
    `Widgets: changed welcome`, and the card now reads *Hello*.
11. A new capability needs consent again:

    ```sh
    printf '  permissions:\n    hosts: ["https://status.acme.dev"]\n' >> /tmp/platform/widgets/my-pipelines/widget.yaml
    git -C /tmp/platform commit -qam host
    ```

    **Sync now** → **Review changes** with my-pipelines *Call*
    `https://gitlab.com, https://status.acme.dev`. (This is the widget's full set; showing
    only the new host is slice 9.) **Discard** → back to the list, still on the previous
    commit. **Sync now** → the same review → **Approve and apply** → changelog.
12. A broken repo is never applied:

    ```sh
    sed -i '' 's#../../catalog/services/#../../../../etc#' /tmp/platform/widgets/service-catalog/widget.yaml
    git -C /tmp/platform commit -qam break
    ```

    **Sync now** → **1 lint error: this version can't be applied**, listing
    `widgets/service-catalog/widget.yaml spec.source.path`, with no apply button.
    **Discard** → the last good widgets are still listed.
13. Quit and relaunch. The app syncs on launch without blocking: the widget list appears
    right away, and the same lint review follows once the fetch has finished.

To start over, quit the app and repeat 5.2.

---

### 5.6 Shaping rows with `source.rows`

Tools often wrap the list you want, for example `kubectl get pods -o json` prints
`{"items": [...]}`. Point `rows` at it with a dot path and each element becomes a row:

```yaml
spec:
  source:
    type: command
    executable: kubectl
    args: [get, pods, -o, json]
    rows: items
```

List items are addressed by index (`contexts.0.items`). A key that contains dots goes in
brackets as one segment: `metadata.annotations[slack.com/channel]`, which is handy for
Backstage annotations. The same path syntax works for `rows`, column `field`s and an enum
input's `field`. `rows` is applied before the
500-row cap, so a view shows at most 500 rows after selection. `aws --query` and
`gh --jq` remain a fine alternative when the tool can shape its own output. There are
no filters or expressions in `rows`; filtering arrives in slice 14. `rows` does not
change what a widget may do, so it never needs fresh consent.

### 5.7 Identity cards with `kv`

A `kv` view shows **one** row as label/value pairs, which suits "who am I" answers:

```yaml
spec:
  source:
    type: command
    executable: kubectl
    args: [config, view, --minify, -o, json]
    rows: contexts
  view:
    type: kv
    columns:
      - { field: name, label: Context }
      - { field: context.cluster, label: Cluster }
      - { field: context.namespace, label: Namespace }
```

Without `columns`, every top-level field is listed in key order, nested values as compact
JSON. If the source returns more than one row, the first is shown with a "+ N more rows"
note: use a table for lists.

### 5.8 Refreshing on a schedule

`refresh` re-runs a widget on its own while its dashboard is on screen:

```yaml
spec:
  refresh: 1m        # <n>s, <n>m or <n>h; at least 15s
```

- Lint refuses anything shorter than **15s** (`refresh-too-short`).
- Widgets run one at a time, with a little jitter so equal intervals don't line up.
- Refreshing pauses while the window is hidden, after a minute without focus, in edit
  mode and during a sync review. When it resumes, an overdue widget runs once.
- After a failed run the interval doubles, up to 10 minutes (or the widget's own interval,
  if longer), and resets on success.
- Every widget with a data source shows "updated … ago" and a **Refresh** button; **Sync now** re-runs all of
  them and resets their timers. Without `refresh`, a widget runs only on those occasions.

### 5.9 Markdown from a file or a command

A `markdown` view with a source renders text instead of a table. `.md` and `.txt` files are
read as text, a command's non-JSON output is text already, and an http source may return
`text/markdown` or `text/plain`:

```yaml
spec:
  source:
    type: file
    path: ../../docs/
    glob: announcements.md
  refresh: 5m
  view:
    type: markdown
```

The first row's `value` is rendered (or the field named by a single `columns` entry), up to
256 KB. `content` is for static widgets only: a widget with both `content` and a source
fails lint.

### 5.10 Optional command arguments

A command argument that uses an **optional** input which has no value is left out, so an
optional flag disappears instead of being passed empty. Optional means the input says
`required: false` explicitly: an input that leaves `required` out still asks for setup before
a command uses it. The whole argument is dropped, so write the flag and its value as one
argument:

```yaml
# pharos.yaml
spec:
  inputs:
    aws_profile: { type: string, required: false, label: AWS profile }

# widgets/aws-identity/widget.yaml
spec:
  source:
    type: command
    executable: aws
    args: [sts, get-caller-identity, --output, json, "--profile={{ user.aws_profile }}"]
```

With no AWS profile in Settings the CLI runs as `aws sts get-caller-identity --output json`.
This applies to command arguments only: in an http URL or header, a missing value is still
an error, and a **required** input always asks for setup first. So does an optional enum
value that went stale because its choice disappeared.

### 5.11 Inputs: who provides them

A widget can declare inputs (a namespace, a project). Where the value comes from depends on where the widget is placed:

- **Platform inputs** (`spec.inputs` in `pharos.yaml`) are set once per person: in **About you**, shown after the first
  Approve and apply, or later in Settings.
- **Platform dashboards** are read-only and the same for everyone, so they should place widgets with a literal or an
  inferred value only. Leave the value out for a general widget:

  ```yaml
  # dashboards/cluster.yaml
  - widget: pods
    inputs:
      namespace: "{{ user.team }}"
  ```

  A platform placement that leaves out a value its widget needs shows "ask your platform team".
- **Your own dashboards**: add the widget and the card asks for what is missing (**Needs setup**). Save, and it runs.
  In edit mode, **Inputs** in the card header changes any input later, so two Pods cards can watch different
  namespaces. A value copied by Duplicate shows as read-only text with **Replace**.

What you type is plain data: it is never read as a template, and it is percent-encoded whole in URLs.

### 5.12 The catalog

Pharos reads the software catalog in Backstage's format, so existing `catalog-info.yaml`
files work unchanged. Put them under `catalog/` (or the folder named by
`spec.catalog.path` in `pharos.yaml`); several documents per file (`---`) are fine:

```yaml
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: payment-service
  links:
    - { url: https://gitlab.com/acme/payment-service, title: Repository }
spec:
  type: service
  lifecycle: production
  owner: payments-team        # group:default/payments-team
  system: payments
  dependsOn: [resource:postgres-payments]
```

- Kinds: Component, API, System, Domain, Group, User, Resource. Location and Template are
  ignored with a warning.
- Files with another `apiVersion` (plain data that widgets read) are left alone.
- References follow Backstage: `kind:namespace/name`, with the kind and the `default`
  namespace filled in per field (`owner` means a group). `dependsOn` must name its kind.
- `pharos lint` reports, as **errors**:
  - missing required fields per kind;
  - a reference defined twice;
  - an `owner`, `system`, `domain`, `memberOf`, `parent` or `subcomponentOf` that
    isn't in the catalog;
  - catalog files that link out of the repository;
  - files over 1 MB, or more than 5,000 entities.

  A `dependsOn`, `providesApis` or `consumesApis` target outside the catalog is a
  **warning**.
- Names and namespaces follow Backstage's rule: letters and digits joined by single
  `-`, `_` or `.`, at most 63 characters. So `..`, `a--b` or `-a` is the lint error
  `catalog-invalid-name`, and that entity is not indexed. Every part of a reference
  follows the same rule.
- Browse it from the command line. `show` takes a full reference or a bare name; a name
  shared by several entities exits 2 and lists their references:

  ```sh
  cargo run -q -p pharos-cli -- catalog ls <repo> --kind component --owner payments-team
  cargo run -q -p pharos-cli -- catalog show <repo> component:payment-service
  cargo run -q -p pharos-cli -- catalog show <repo> payment-service
  ```
- **The app keeps an index of the catalog** as of the last *applied* sync, just like
  widgets and dashboards:
  - a sync waiting for review, or a discarded one, leaves it unchanged;
  - disconnecting removes it.

  The sync review has a **Catalog** line (entities added, changed, removed). A sync that
  changes only catalog files is applied like any other; it is not treated as "nothing
  changed". The frontend reads the index through two read-only commands,
  `list_entities` (filters: kind, owner, lifecycle, type, tag and a text query) and
  `get_entity` (by reference, with relations). Neither one reads the clone or runs
  anything.
- **Browse it in the app:**
  - The sidebar's **Catalog** group lists each kind present: Components, APIs, Systems,
    Domains, Resources, and Teams (the Groups).
  - Each kind has an explorer with a search box and Owner, Lifecycle, Type and Tag filters.
    The filters are remembered per kind on this device.
  - An entity page shows the title with its kind and lifecycle, the owner and system, and
    the entity's `metadata.links`. Below that are **About** and **Ownership & relations**:
    the owning team with its Slack and on-call annotations, then what the entity depends
    on, provides, consumes and is used by.
  - A team's page lists its members and what it owns.
  - A reference to something that isn't in the catalog is shown greyed out, marked "not in
    catalog".
  - Clicking a link opens it in your browser from Rust (`open_entity_link`). The page
    sends only the entity and the link's position, never a URL. Only `http` and `https`
    links open.

## 6. How trust works

- **Capabilities are derived, not declared.** Hosts, executables and repo paths come
  from each widget's `spec.source`. `spec.permissions` can only add hosts.
- **One approval per capability set.** The app stores a hash of the set you approved.
  A sync with the same set applies silently; any change shows the review again.
- **The frontend can't forge a sync.** The plan lives in the Rust engine between
  review and apply; the UI only sends "apply, with consent: yes/no". Apply refuses
  if the repo has lint errors, if the clone moved since the review, or if consent is
  missing.
- **Files on disk match what was approved.** Discard resets the clone to the last
  applied commit.
- **git can't hang or escape.** Every call runs with stdin closed, no terminal prompts,
  SSH in batch mode (unless you configured your own SSH command) and a 120 s timeout.
  Only the `file`, `git`, `http(s)` and `ssh` transports are allowed.
- **Strict CSP.** The production webview loads only the app's own scripts and styles.

Slice 3 adds execution-time enforcement against the approved set; see
`docs/restart-plan.md` §3.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `cargo test` fails in `generate_context!` about a missing `dist` folder | Run `npm run build -w app` once |
| CI fails on `git diff -- app/src/bindings.ts` | Run `cargo test` and commit the regenerated file |
| **git could not clone** with `Host key verification failed` | The app never prompts. Run `ssh -T git@<host>` once in a terminal to accept the host key |
| `Permission denied (publickey)` | Load your key into the agent (`ssh-add`); passphrase prompts are disabled inside the app |
| **git took too long and was stopped** | A git call ran over 120 s; check the network or VPN and retry |
| A private HTTPS repo fails to authenticate | Set up a git credential helper in a terminal first; the app has no login prompt |
| The app opens on an old state | Quit and delete the app data folder from 5.2 |

## 8. Further reading

- [`docs/restart-plan.md`](docs/restart-plan.md): domain model, trust model, architecture, slice plan
- [`docs/demos/`](docs/demos): acceptance script for each slice
- [`SESSIONS.md`](SESSIONS.md): backlog and decision log (D-001…)
- [`CLAUDE.md`](CLAUDE.md): rules for contributors and coding agents
