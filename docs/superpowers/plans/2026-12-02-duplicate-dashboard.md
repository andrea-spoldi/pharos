# T-035 Duplicate Dashboard Rename Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the dashboard "Customize" action to "Duplicate" everywhere it names the current behaviour: UI, IPC, engine, tests and docs.

**Architecture:** A pure rename with no behaviour change. The engine method and the Tauri command are renamed, bindings are regenerated, the toolbar label changes, and current docs follow.

**Tech Stack:** Rust (pharos-engine, src-tauri, tauri-specta `=2.0.0-rc.26`), SolidJS + vitest.

**Spec:** `docs/superpowers/specs/2026-12-02-duplicate-dashboard-design.md`.

## Global Constraints
- **Exact copy:** the button label is `Duplicate`; its title is `Make an editable copy of this dashboard`.
- **New names:**
  - `Engine::duplicate_dashboard(&mut self, platform_id: &str) -> Result<DashboardView>`;
  - Tauri `duplicate_dashboard(state, platform_id: String)`;
  - bindings `commands.duplicateDashboard(platformId)`.
- **Not edited:**
  - `crates/pharos-engine/src/migrations/*.sql`;
  - the slice-history rows of `docs/restart-plan.md` §5;
  - dated records in SESSIONS.md, `docs/sessions-archive.md`, `docs/superpowers/specs|plans` from before today.
- **Gates:**
  - `cargo fmt --all --check`;
  - `cargo clippy --all-targets -- -D warnings`;
  - `cargo test`;
  - `npm run typecheck -w app`;
  - `npm test -w app`;
  - lint of the example clean;
  - no bindings drift.

## Review Focus
1. **A leftover "Customize" in user-facing text** on dashboards, such as the toolbar or a demo step. Test: Dashboards test asserts no button named "Customize". Verification: a `git grep -i customiz` over `app/src`, `README.md`, `docs/demos` and `app/PRODUCT.md` shows only intended mentions (entity pages later, dated records).
2. **A stale IPC name**, if the frontend still called `customizeDashboard`. Typecheck catches it once bindings regenerate.

---

### Task 1: Rename engine, command and UI

**Files:**
- Modify:
  - `crates/pharos-engine/src/lib.rs`: method and comment;
  - `crates/pharos-engine/src/dashboard.rs` and `db.rs`: comments;
  - `crates/pharos-engine/tests/dashboards.rs` and `placement_inputs.rs`: calls and test names `customize_*` → `duplicate_*`;
  - `src-tauri/src/commands.rs` and `lib.rs`;
  - `app/src/bindings.ts`: generated;
  - `app/src/components/DashboardEditor.tsx`, `PlacementInputs.tsx` and `app/src/screens/Dashboards.tsx`: label and comments;
  - `app/src/screens/Dashboards.test.tsx` and `Home.test.tsx`.

**Interfaces:**
- Produces: the names in Global Constraints.

- [ ] **Step 1: Update the tests first.**
  - **`Dashboards.test.tsx`:**
    - the mock is `duplicateDashboard`;
    - the tests are renamed `duplicate_is_hidden_on_the_landing_dashboard`, `duplicate_shows_on_a_non_landing_platform_dashboard` and `duplicates a non-landing platform dashboard and opens the copy`;
    - they find `button { name: "Duplicate" }` and expect `commands.duplicateDashboard` called with `"p:ops"`;
    - the "shows" test also asserts `queryByRole("button", { name: "Customize" })` is null and the Duplicate button's `title` is the exact copy.
  - **`Home.test.tsx`:** the mock and `sidebar_refreshes_after_duplicate_and_landing` click "Duplicate".
  - **Engine tests:** call `duplicate_dashboard`; rename every `customize_*` test to `duplicate_*`.
- [ ] **Step 2: Run.**
  - `npm test -w app -- Dashboards Home`: Expected: the renamed tests fail (no "Duplicate" button).
  - `cargo test -p pharos-engine --test dashboards`: Expected: compile error (no `duplicate_dashboard`).
- [ ] **Step 3: Implement the renames.** Then run `cargo test` to regenerate the bindings.
- [ ] **Step 4: Run every gate.**
  - Expected: green.
  - `git grep -n customize_dashboard` and `git grep -n customizeDashboard` find nothing outside dated records.
- [ ] **Step 5: Commit** `refactor: rename dashboard Customize to Duplicate (UI, IPC, engine)`, including `bindings.ts`.

### Task 2: Docs

**Files:**
- Modify:
  - `README.md`, line ~412: "A value copied by Duplicate shows…";
  - `app/PRODUCT.md`, the Planned line: "user dashboards with a Duplicate copy";
  - `docs/restart-plan.md`, the design text at ~161: `"Duplicate" copies them…`. The §5 history rows stay;
  - `docs/demos/08b-user-composites.md`, `11-sidebar.md` and `12-widget-inputs.md`: steps say **Duplicate**. The 08b title keeps its slice name, with "(the action is now called Duplicate)" added once.

- [ ] **Step 1: Edit.**
- [ ] **Step 2: Check** `git grep -n -i customiz -- README.md app/PRODUCT.md docs/demos app/src`.
  - Expected: no dashboard-action mentions left, except the 08b title note.
- [ ] **Step 3: Commit** `docs: dashboard Customize is now Duplicate`.
