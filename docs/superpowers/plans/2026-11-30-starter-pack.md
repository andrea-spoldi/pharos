# Starter widget pack (T-030, D-045) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `examples/platform-repo/` becomes a realistic starter pack that exercises every runtime and every slice-11 feature (rows, kv, refresh, markdown from a source), and it lints clean.

**Architecture:** One small engine change, then content and docs. The engine change: in command args, an argument that references an optional value that is unset or empty is dropped, so `--profile={{ user.aws_profile }}` disappears when no profile is set (D-045, user choice S-018). Everything else is YAML in the example repo, README sections, and a demo script.

**Tech Stack:** Rust (pharos-engine, pharos-manifest lint + insta), YAML, Markdown.

**Spec:** `docs/superpowers/specs/2026-11-27-data-shaping-design.md`, section *T-030 — Starter widget pack*.

## Global Constraints

- Nothing executable crosses IPC; no new command. Consent stays derived from `spec.source`. The new widgets add executables (`aws`, `gh`) and hosts (`https://gitlab.com`), which is expected re-consent for anyone who synced the old example.
- `pharos lint examples/platform-repo` passes with 0 errors and 0 warnings (`example_repo_is_clean`).
- The arg-omission rule applies to **command args only**. URLs and headers keep the `MissingValue` error. A **required** value that is missing still errors (it never reaches the run: needsSetup).
- Gates: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run typecheck -w app`, `npm test -w app`, and the bindings drift check (`git diff --exit-code app/src/bindings.ts` after `cargo test`).

## Review Focus

1. **An optional value set to an empty string** (a cleared Settings field) is dropped like an unset one, not passed as `--profile=`. Test in Task 1 (`empty_optional_arg_is_dropped`).
2. **An arg with literal text and no template** is never dropped, even if it is `""` in the manifest. Test in Task 1 (`literal_empty_arg_is_kept`).
3. **A required input that is somehow missing** at run time still errors, rather than silently dropping the arg. Test in Task 1 (`missing_required_arg_still_errors`).
4. **The engine tests that edit the example repo** (`tests/sync.rs` replaces `refresh: 30s` in k8s-context; `tests/command.rs`) keep working after the rewrite. Covered by the Task 2 gate.
5. **Widget inputs that are optional with no default and no placement value** are dropped the same way as user inputs. Test in Task 1 (`optional_widget_input_arg_is_dropped`).

---

### Task 1: Engine — drop command args whose optional value is absent (D-045)

**Files:**
- Modify: `crates/pharos-engine/src/lib.rs` (command branch of the run, ~l.1121–1137; `Values` ~l.1298)
- Test: `crates/pharos-engine/tests/command.rs`

**Interfaces:**
- Produces: when rendering each command arg, a template reference that resolves to nothing or to `""`, where the input is optional (platform `spec.inputs[k].required == false` for `user.*`; widget `spec.inputs[k].required == false` with no default and no placement value for `inputs.*`), drops **that whole arg**. Any other missing value is the existing `EngineError::MissingValue`. Args without templates are passed unchanged.

- [ ] **Step 1:** Write the failing tests in `tests/command.rs`, using a test widget that runs `/bin/echo` and asserts on the printed text:
  - `optional_user_arg_is_dropped`: args `[a, "--profile={{ user.aws_profile }}", b]` with `aws_profile` optional and unset → output `a b`
  - `optional_user_arg_is_passed_when_set`: set to `dev` → `a --profile=dev b`
  - `empty_optional_arg_is_dropped`: set to `""` → `a b`
  - `optional_widget_input_arg_is_dropped`: widget input `region` optional, no default, no placement value → dropped
  - `literal_empty_arg_is_kept`: `/usr/bin/printf` with args `["[%s]", a, "", b]` → output `[a][][b]`
  - `missing_required_arg_still_errors`: a required widget input with no value → `MissingValue`
- [ ] **Step 2:** Run `cargo test -p pharos-engine --test command`. Expect FAIL.
- [ ] **Step 3:** Implement. `Values` also needs the platform input definitions, to tell optional from required.
- [ ] **Step 4:** Run the gates. Expect PASS.
- [ ] **Step 5:** Commit `feat(engine): drop a command arg whose optional value is unset (D-045)`.

### Task 2: The starter pack in `examples/platform-repo/`

**Files:**
- Modify: `pharos.yaml` (add the optional input `aws_profile`: `{ type: string, required: false, label: AWS profile }`), `widgets/service-catalog` (add a `runbook` column), `widgets/k8s-context` (rewrite), `widgets/my-pipelines` (keep `refresh: 1m`), `widgets/welcome` (tighter copy), `dashboards/home.yaml` (re-laid out), `catalog/services/*.yaml` (add `spec.runbook`; `description` already there), `catalog/teams/*.yaml` (add `spec.oncall`, `spec.lead`)
- Create: `widgets/team-directory`, `widgets/aws-identity`, `widgets/my-merge-requests`, `widgets/my-pull-requests`, `widgets/pods`, `widgets/announcements`, `docs/announcements.md`, `dashboards/teams.yaml`, `dashboards/cluster.yaml`
- Delete: `examples/platform-repo/.DS_Store`
- Test: `crates/pharos-manifest/tests/lint.rs` (`example_repo_is_clean` counts and its capabilities snapshot), `crates/pharos-engine/tests/*` unchanged but must pass

**Interfaces (widgets, exactly as the spec table):**
- `k8s-context`: command `kubectl config view --minify -o json`, `rows: contexts`, kv with columns `name`, `context.cluster`, `context.namespace`, `context.user`; `refresh: 30s` (tests/sync.rs edits that line), `timeout: 5s`
- `aws-identity`: command `aws sts get-caller-identity --output json "--profile={{ user.aws_profile }}"` → kv `Account`, `Arn`, `UserId`
- `my-merge-requests`: http `https://gitlab.com/api/v4/merge_requests?scope=assigned_to_me&state=opened`, header `PRIVATE-TOKEN: "{{ secrets.GITLAB_TOKEN }}"` → table `title`, `references.full`, `author.username`, `web_url`
- `my-pull-requests`: command `gh search prs --author=@me --state=open --json title,url,repository` → table `title`, `repository.nameWithOwner`, `url` (catalog only: on no dashboard)
- `pods`: widget input `namespace` (string, required); command `kubectl get pods -n "{{ inputs.namespace }}" -o json`, `rows: items` → table `metadata.name`, `status.phase`, `spec.nodeName`; `refresh: 30s`
- `team-directory`: file `catalog/teams/*.yaml` → table `metadata.name`, `spec.slack`, `spec.oncall`, `spec.lead`
- `announcements`: file `docs/announcements.md` (path `../../docs/`, glob `announcements.md`) → markdown; `refresh: 5m`. Three entries: a deprecation with a date, a new golden path, a maintenance window.
- Dashboards:
  - `home`: `welcome` (0,0,4,2), `announcements` (4,0,4,4), `k8s-context` (8,0,4,2), `aws-identity` (8,2,4,2), `service-catalog` (0,4,12,4), `my-merge-requests` (0,8,6,4), `my-pipelines` (6,8,6,4) with its existing `project` input. The kv cards sit top right and the catalog gets the widest slot.
  - `teams`: `team-directory` (0,0,12,3), `service-catalog` (0,3,12,4)
  - `cluster`: `k8s-context` (0,0,4,3), `pods` (4,0,8,6) with `namespace: default`
  - `on-call-overview` is unchanged and must still lint and render.

- [ ] **Step 1:** Update `example_repo_is_clean` to the new counts (11 widgets, 3 dashboards, 4 catalog files). Run it. Expect FAIL.
- [ ] **Step 2:** Write the YAML and Markdown.
- [ ] **Step 3:** Run `cargo run -p pharos-cli -- lint examples/platform-repo` (expect `0 errors, 0 warnings`), then `INSTA_UPDATE=always cargo test -p pharos-manifest`, and review the capabilities snapshot diff: it should add exactly `aws`, `gh`, `https://gitlab.com` for the new widgets, plus `docs/announcements.md` and `catalog/teams` paths.
- [ ] **Step 4:** Run the gates, including the bindings drift check. Expect PASS.
- [ ] **Step 5:** Commit `feat(examples): starter widget pack and dashboards`.

### Task 3: Docs and demo

**Files:**
- Modify: `README.md` (`5.6` keeps rows; add `5.7 Identity cards with kv`, `5.8 Refreshing on a schedule` (15s minimum, pause rules, Refresh button, backoff), `5.9 Markdown from a file or command`, `5.10 Optional command arguments` (D-045), each with a short YAML example; the CLI query tip stays in 5.6), `SESSIONS.md` (D-045, T-030 in-progress), the spec's T-030 *Implementation notes*
- Create: `docs/demos/11-data-shaping.md`

- [ ] **Step 1:** Write the README sections. Check that every YAML example in them is valid: paste each into a scratch repo, run `pharos lint`, and expect it clean.
- [ ] **Step 2:** Write the demo, to be run in the real app in both themes:
  - sync the example repo and approve consent
  - kv cards (k8s-context, aws-identity with and without `aws_profile` in Settings)
  - the pods table via `rows: items` on Cluster
  - announcements rendered from the file
  - my-pipelines refreshing with "updated … ago" moving, and a pause on window hide
  - a deliberate `rows: itemz` typo producing the clear error
- [ ] **Step 3:** Write D-045 and the implementation notes. Run the gates.
- [ ] **Step 4:** Commit `docs: starter pack walkthrough, D-045, demo 11-data-shaping`.
