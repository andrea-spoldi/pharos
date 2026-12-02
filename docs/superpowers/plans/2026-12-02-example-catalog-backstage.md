# T-033c Example Catalog in Backstage Format Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite `examples/platform-repo/catalog/` in Backstage format. Teach field paths a bracketed key segment (`metadata.annotations[slack.com/channel]`), so the team directory can show annotations.

**Architecture:** `pharos-manifest` gets one segment parser. Three places use it:
- lint (`dot_path_problem`);
- the engine's `run::select`, which the Settings enum choices also use (`settings.rs` drops its private `dot_path`);
- the frontend's `field()`, which mirrors it.

The two sides are held together by the shared cases in `testdata/dot-paths.json`. After that, the example data and the two widget manifests are rewritten.

**Tech Stack:** Rust (`pharos-manifest`, `pharos-engine`), TypeScript (`app/src/views/fields.ts`, vitest), YAML.

**Spec:** `docs/superpowers/specs/2026-12-02-example-catalog-backstage-design.md`

## Global Constraints
- `pharos-manifest` and `pharos-engine` must not depend on Tauri.
- Do not hand-edit `app/src/bindings.ts`. This plan changes no IPC types, so the bindings drift check must stay clean.
- A path without `[` or `]` must behave exactly as today. Every existing case in `testdata/dot-paths.json` must still pass on both sides.
- Bracket syntax:
  - `[...]` holds one literal key: everything up to the next `]`. There is no escaping and no nesting.
  - It may follow a segment directly (`a[b.c]`) and may be followed by `.x` or by another `[...]`.
- Lint problem strings, as exact text:
  - existing: `empty`, `contains whitespace`, `empty segment`;
  - new: `unclosed \`[\``, `empty \`[]\``, `stray \`]\``, `text after \`]\``.
- `examples/platform-repo` lint must end `0 errors, 0 warnings`.
- Gates:
  - `cargo fmt --all --check`;
  - `cargo clippy --all-targets -- -D warnings`;
  - `cargo test`;
  - `npm run typecheck -w app`;
  - `npm test -w app`;
  - `cargo run -q -p pharos-cli -- lint examples/platform-repo`;
  - `git diff --exit-code app/src/bindings.ts`.

## Review Focus
1. **Malformed paths at run time:** `a[b`, `a]b` or `a[b]c` in a column must give an empty cell (not found), never a crash. This is covered by shared cases in Task 1.
2. **Brackets after an array:** `list[0]` must index like `list.0`, using the same JS `Number()` rules. This is a shared case in Task 1.
3. **The Settings team picker on the new example:** the choices must still be `["payments-team", "platform-team"]`. Groups stay one per file in `catalog/teams/`. This is the engine settings test in Task 2.
4. **Engine tests that count the example's services:** adding `ledger` makes 3. Update the assertions to 3, and don't move `ledger` out to keep them at 2. Task 2.
5. **Rows paths with brackets in lint:** `rows: items[a.b]` is valid, and `rows: items[` is `invalid-rows-path (unclosed \`[\`)`. Unit tests in Task 1.

---

### Task 1: Bracketed key segments in field paths

**Files:**
- Create: `crates/pharos-manifest/src/dot_path.rs`.
- Modify:
  - `crates/pharos-manifest/src/lib.rs` (`pub mod dot_path;` and `pub use dot_path::segments;`);
  - `crates/pharos-manifest/src/validate.rs:200` (`dot_path_problem` delegates);
  - `crates/pharos-engine/src/run.rs:72-80` (`select` uses `segments`; update its doc comment);
  - `crates/pharos-engine/src/settings.rs:238-246` (use `crate::run::select`; delete `dot_path`);
  - `app/src/views/fields.ts` (`field()` and a new exported `segments()`);
  - `testdata/dot-paths.json`.
- Test:
  - unit tests in `dot_path.rs`;
  - `app/src/views/fields.test.ts`;
  - the shared cases run by `run.rs` (line ~518) and by `fields.test.ts`.

**Interfaces:**
- Produces: `pharos_manifest::segments(path: &str) -> Result<Vec<&str>, &'static str>`.
  - `Err` carries one of the problem strings from Global Constraints. Checks run in this order: `empty`, `contains whitespace`, then a left-to-right scan.
- Produces: `dot_path_problem(path) = segments(path).err()`. Its signature is unchanged.
- Produces: `export function segments(path: string): string[] | undefined` in `fields.ts`. It returns `undefined` where Rust returns `Err`. `field()` returns `undefined` for such a path.

- [ ] **Step 1: Write the failing tests**
  - Append these shared cases to `testdata/dot-paths.json`, as `{value, path, found, expected?}`:
    - `{"metadata":{"annotations":{"slack.com/channel":"#pay"}}}`, `metadata.annotations[slack.com/channel]` → found, `"#pay"`.
    - `{"a.b":1}`, `[a.b]` → found, `1`.
    - `{"a":{"b.c":{"d":2}}}`, `a[b.c].d` → found, `2`.
    - `{"a":{"x.y":{"z.w":3}}}`, `a[x.y][z.w]` → found, `3`.
    - `{"a":[1,2]}`, `a[1]` → found, `2`.
    - `{"a":{"b":1}}` with each of `a[b`, `a[]`, `a]b` and `a[b]c` → not found.
  - Rust unit tests in `dot_path.rs`:
    - `segments("metadata.annotations[slack.com/channel]") == Ok(vec!["metadata","annotations","slack.com/channel"])`;
    - `segments("a[b.c].d") == Ok(vec!["a","b.c","d"])`;
    - `segments("[x][y]") == Ok(vec!["x","y"])`;
    - `segments("a.b") == Ok(vec!["a","b"])`;
    - `Err` for:
      - `""` → `empty`;
      - `"a b"` → `contains whitespace`;
      - `"a..b"`, `".a"` and `"a."` → `empty segment`;
      - `"a[b"` → `unclosed \`[\``;
      - `"a[]"` → `empty \`[]\``;
      - `"a]b"` → `stray \`]\``;
      - `"a[b]c"` → `text after \`]\``;
      - `"a[b]."` → `empty segment`.
  - Add one test to `fields.test.ts`: `segments` returns the same arrays as the four Ok cases, and `undefined` for `a[b`.

- [ ] **Step 2: Run the tests and see them fail**
  - Run: `cargo test -p pharos-manifest dot_path`, `cargo test -p pharos-engine shared` and `npm test -w app -- fields`.
  - Expected:
    - Rust fails to compile because `dot_path` doesn't exist;
    - the engine shared-cases test fails on `metadata.annotations[slack.com/channel]`;
    - vitest fails on the new cases.

- [ ] **Step 3: Implement**
  - `segments` is a single left-to-right scan:
    - at `[`, take everything up to the next `]` as one key;
    - after `]`, the next character must be `.`, `[` or the end of the path;
    - otherwise split on `.`.
  - Hook up `dot_path_problem`, `run::select` (`segments(path).ok()?` then the existing fold) and `settings::choices`.
  - Mirror the scan in TypeScript, with `field()` folding over `segments(path)`.

- [ ] **Step 4: Run the tests and see them pass**
  - Run: `cargo test -p pharos-manifest`, `cargo test -p pharos-engine` and `npm test -w app`.
  - Expected: PASS. The existing `lint__rows.snap` is unchanged.

- [ ] **Step 5: Commit**
  - Message: `feat: bracketed keys in field paths (metadata.annotations[slack.com/channel])`.

### Task 2: Example catalog in Backstage format and widget columns

**Files:**
- Replace `examples/platform-repo/catalog/services/{payment-service,notification-service}.yaml` and `catalog/teams/{payments-team,platform-team}.yaml`.
- Create:
  - `catalog/services/ledger.yaml`;
  - `catalog/apis/{payments-api,notifications-api}.yaml`;
  - `catalog/systems/{payments,messaging}.yaml`;
  - `catalog/users/people.yaml` (4 Users in one multi-document file);
  - `catalog/resources/postgres-payments.yaml`.
- Modify:
  - `examples/platform-repo/widgets/service-catalog/widget.yaml` (version `0.3.0`);
  - `examples/platform-repo/widgets/team-directory/widget.yaml` (version `0.2.0`).
- Test:
  - `crates/pharos-manifest/tests/catalog.rs` (new `example_catalog_is_clean`);
  - `crates/pharos-engine/tests/run.rs`, `settings.rs` and `dashboards.rs` (update assertions);
  - CLI snapshots in `crates/pharos-cli/tests`.

**Interfaces:**
- Consumes: bracket paths from Task 1.

**Content (spec values):**
- Every entity is `apiVersion: backstage.io/v1alpha1`.
- **Components** (`spec.type: service`), each with `metadata.description`:

  | Name | Lifecycle | Owner | System | Other refs |
  |---|---|---|---|---|
  | `payment-service` | production | payments-team | payments | `providesApis: [payments-api]`, `consumesApis: [notifications-api]`, `dependsOn: [resource:postgres-payments]` |
  | `notification-service` | production | platform-team | messaging | `providesApis: [notifications-api]` |
  | `ledger` | experimental | payments-team | payments | `dependsOn: [resource:postgres-payments]` |

- **`payment-service` extras:**
  - `metadata.links`: Repository (`https://gitlab.com/example/payment-service`) and Runbook (`https://runbooks.acme.dev/payment-service`);
  - `metadata.annotations`:
    - `slack.com/channel: payments-team`;
    - `pharos.io/oncall: "@payments-oncall"`;
    - `gitlab.com/project-id: "4242"`;
    - `backstage.io/kubernetes-id: payment-service`;
    - `pagerduty.com/service-id: PX1234`.
- **APIs:** `spec.type: openapi`, `lifecycle: production`, `owner` the owning team, `system`, and a short inline `definition: |` OpenAPI stub.
- **Systems:** `payments` (owner payments-team) and `messaging` (owner platform-team).
- **Groups** (`spec.type: team`, `children: []`):
  - `spec.profile.displayName`: "Payments Team" and "Platform Team";
  - `spec.profile.email`: `payments@acme.dev` and `platform@acme.dev`;
  - annotations `slack.com/channel` (`payments-team`, `platform-team`) and `pharos.io/oncall` (`"@payments-oncall"`, `"@platform-oncall"`).
- **Users:**
  - `priya.raman` and `marco.bianchi` are members of `payments-team`;
  - `jonas.weber` and `sara.lind` are members of `platform-team`;
  - each has `spec.profile.displayName` and `email`.
- **Resource:** `postgres-payments`, `type: database`, owner payments-team, system payments.
- **service-catalog columns:**
  - `metadata.name` Service;
  - `metadata.description` Description;
  - `spec.type` Type;
  - `spec.lifecycle` Lifecycle;
  - `spec.owner` Owner;
  - `spec.system` System.
- **team-directory columns:**
  - `metadata.name` Team;
  - `spec.profile.displayName` Display name;
  - `metadata.annotations[slack.com/channel]` Slack;
  - `metadata.annotations[pharos.io/oncall]` On-call;
  - `spec.profile.email` Email.

- [ ] **Step 1: Write the failing test** `example_catalog_is_clean` in `crates/pharos-manifest/tests/catalog.rs`.
  - Load `../../examples/platform-repo`, following the access pattern of the other tests in this file.
  - Assert there are no catalog diagnostics.
  - Assert the entity counts per kind: Component 3, API 2, System 2, Group 2, User 4, Resource 1.
  - Assert `payment-service` has the 5 annotations listed above.
- [ ] **Step 2: Run** `cargo test -p pharos-manifest example_catalog`.
  - Expected: FAIL, because there are 0 Backstage entities.
- [ ] **Step 3: Write the YAML and the widget columns** listed above.
- [ ] **Step 4: Fix the engine tests that pinned the old data, and nothing else:**
  - `run.rs:44-50`:
    - the names become `["ledger","notification-service","payment-service"]`, which is file order;
    - `spec.tier` becomes `spec.lifecycle == "production"`;
    - the row index follows.
  - Every `rows.len() == 2` that reads the example's `catalog/services` becomes `3`. Check each of `run.rs:67,194,256,331` and `dashboards.rs`; leave the ones that use their own fixture alone.
  - The `settings.rs` team choices stay `["payments-team","platform-team"]`. That test must pass without being edited.
- [ ] **Step 5: Update the CLI snapshots and run the gates**
  - Run `INSTA_UPDATE=always cargo test` and review the snapshot `git diff`: catalog file counts and `catalog ls` output only.
  - Then run every gate in Global Constraints.
  - Expected: all green, and lint reports `10 catalog files: 0 errors, 0 warnings` (12 widgets, 3 dashboards).
- [ ] **Step 6: Commit**
  - Message: `feat(examples): example catalog in Backstage format; table widgets read the new fields`.

### Task 3: Demo script and docs

**Files:**
- Create: `docs/demos/slice-15-example-catalog.md`.
- Modify: the README catalog section (§5.12), adding the bracket syntax to wherever it documents column `field` paths. Search `README.md` for `field:`.

- [ ] **Step 1: Write the demo.** Steps in the real app (`npm run dev`):
  1. Run `pharos lint examples/platform-repo`: it must be clean.
  2. Run `pharos catalog ls examples/platform-repo`: 14 entities.
  3. Run `pharos catalog show examples/platform-repo payment-service`: links, annotations and relations.
  4. Sync the example in the app.
  5. The Service Catalog shows 3 rows with Type, Lifecycle and System.
  6. The Team Directory shows Slack `payments-team` and on-call `@payments-oncall`.
  7. In Settings, "Your team" lists payments-team and platform-team.
  8. Edit a column to `metadata.annotations[slack.com/channel`, run lint, and see `invalid-rows-path`. This applies to rows paths only. If columns are not linted, say so and use `rows:` in the demo instead.
- [ ] **Step 2: Commit**
  - Message: `docs: T-033c demo and bracketed field paths`.

## Notes and rulings made while planning
- **The "dangling-owner fixture" goal is already met.** `crates/pharos-manifest/tests/fixtures/backstage/catalog/broken.yaml` `[1].spec.owner: nobody` is reported as `catalog-dangling-ref` in `lint__backstage.snap`. No new fixture.
- **Column `field` paths are not linted today**; only `spec.source.rows` is. Adding column linting is out of scope. A malformed column path shows an empty cell (Review Focus 1).
