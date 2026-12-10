# Example Entity Sections, Docs, Demo Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The example repo ships a service entity page with seven sections and three presets, and slice 16 is documented and demoed.

**Architecture:**
- Content only: YAML in `examples/platform-repo`, markdown docs, and one demo script.
- Engine test fixtures stop picking up the example page by default.
- One new engine test syncs the full example.

**Tech Stack:** YAML manifests, Rust integration tests (pharos-engine, pharos-cli), Markdown.

**Spec:** `docs/superpowers/specs/2026-12-10-example-entity-sections-design.md`

## Global Constraints

- **Lint line:** `19 widgets, 3 dashboards, 11 catalog files, 1 entity page: 0 errors, 0 warnings`.
- **No behaviour change:** no engine or app code changes besides the test fixture.
- **Catalog values:** they appear only in URL paths and queries, command args and file globs, never in a host, path or executable (D-051).
- **Gates:**
  - `cargo fmt --all --check`;
  - `cargo clippy --all-targets -- -D warnings`;
  - `cargo test`;
  - `npm run typecheck -w app`;
  - `npm test -w app`.

## Review Focus

1. **The example syncs and lints clean.** Applying the example's sync doesn't ask about `entity-logs`, `entity-incidents` or `entity-cost`, because they're off-by-default section-only widgets (D-055). Tested in Task 1.
2. **Payment-service:** the developer preset is selected and cost is unavailable (`acme.dev/cost-center` missing). Tested in Task 1.
3. **Another team's component** (notification-service): it has `mine: false` and the same sections. Tested in Task 1.
4. **Existing engine tests** still pass unchanged with the default fixture. Checked by the Task 1 run.
5. **Docs and demo:** every command they quote runs, and every expected line matches. Checked by hand in Task 2.

---

### Task 1: Example page, widgets and fixture

**Files:**
- Create:
  - `examples/platform-repo/entity-pages/component.yaml`;
  - `examples/platform-repo/widgets/entity-{pipelines,pods,docs,apis,logs,incidents,cost}/widget.yaml`;
  - `examples/platform-repo/docs/components/payment-service.md`;
  - `crates/pharos-engine/tests/example_page.rs`.
- Modify:
  - `examples/platform-repo/pharos.yaml`: secrets `LOKI_TOKEN` and `PAGERDUTY_TOKEN`;
  - `crates/pharos-engine/tests/common/mod.rs`: `Fixture::new` skips `entity-pages` and `widgets/entity-*`, and a new `Fixture::full()` copies everything;
  - `crates/pharos-cli/tests/cli.rs`: the lint line, and `entity_pages` is now 1.

- [ ] **Step 1: Write failing tests:**
  - In `cli.rs`, change the expected example lint line to the Global Constraints line and `report["summary"]["entity_pages"]` to 1.
  - In `example_page.rs`, use `Fixture::full()`, then sync and apply the plan, and set the team input to `payments-team`:
    - `example_sync_skips_off_section_widgets`: the plan's `skipped` contains `entity-logs`, `entity-incidents` and `entity-cost`, and `capability_changes` names none of them.
    - `payment_service_gets_the_developer_view`: `entity_sections("component:default/payment-service")` has `page == Some("component")` and `mine == Some(true)`. The sections in order are pipelines, pods, docs, api, logs, incidents, cost. `cost.missing_annotations == ["acme.dev/cost-center"]`. The enabled ids are `{pipelines, pods, docs, api}`, matching the `developer` preset's sections. There are 3 presets.
    - `another_teams_service_is_not_mine`: notification-service has `mine == Some(false)` and the same 7 section ids.
- [ ] **Step 2: Run** `cargo test -q -p pharos-cli --test cli` and `cargo test -q -p pharos-engine --test example_page`. Expected: FAIL (old lint line; no `Fixture::full`).
- [ ] **Step 3: Implement** the YAML per the spec's table and the widget definitions, plus the fixture change (`copy_dir` takes a skip predicate). The page's `description` fields copy the mockup.
- [ ] **Step 4: Run** `cargo run -q -p pharos-cli -- lint examples/platform-repo` (expected: the Global Constraints line), then `cargo test -q`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all --check`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(examples): service entity page with seven sections and presets`.

### Task 2: Docs and demo

**Files:**
- Create: `docs/catalog.md`, `docs/entity-pages.md`, `docs/demos/slice-16-entity-sections.md`
- Modify: `README.md` (link both docs), `docs/demos/slice-15-example-catalog.md` (the lint line)

- [ ] **Step 1: Write the docs.**
  - **`catalog.md`:**
    - the Backstage format (apiVersion, kinds, multi-document files, `Location`/`Template` warning);
    - discovery and limits;
    - references and default kinds;
    - field paths with `[...]` keys (D-048);
    - the lint codes that apply to the catalog;
    - a CI recipe: a GitLab CI job and a GitHub Actions job that collect each service's `catalog-info.yaml` into `catalog/<team>/<name>.yaml` and open a merge request.
  - **`entity-pages.md`:**
    - the EntityPage YAML, using the example as the reference;
    - matching (kind and type are case-insensitive, and a typed page wins);
    - sections (width, group, `when.annotation`, default);
    - templating (`entity.<field>` fields, `annotations.<full key>`, encoding, and the host/executable rule with the reason);
    - availability (missing annotation or field);
    - presets;
    - preferences: the layers exception > mine/others > all > default, `spec.catalog.team`, the scopes;
    - approval only when a section is turned on;
    - the EntityPage lint codes;
    - what's not in v1 (no reordering, no drag).
- [ ] **Step 2: Write the demo** following the parent spec's demo script:
  1. setup: connect `examples/platform-repo`, sync, set *Your team* to payments-team;
  2. the Developer view on payment-service, with the row-fill layout;
  3. switch to On-call;
  4. turn on Incidents and approve it inline;
  5. notification-service, under *Other teams' components*: apply the Ownership preset, and nothing runs (the baseline-only hint);
  6. Cost greyed out with the missing annotation;
  7. an *Only payment-service* exception, then leave it;
  8. add a section in the clone, sync, and see **New**;
  9. light and dark;
  10. keyboard only through the drawer.
- [ ] **Step 3: Verify** every command quoted in the docs and the demo by running it, and fix any expected output that differs.
- [ ] **Step 4: Run** all gates. Expected: PASS.
- [ ] **Step 5: Commit** `docs: catalog, entity pages, slice 16 demo`.
