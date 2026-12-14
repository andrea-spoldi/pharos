# Sidebar: one dashboard list, Home first — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the sidebar's Platform/Mine groups with one Dashboards list under a pinned Home, mark the user's dashboards with an outlined tile, and drop the sample repo's duplicate Teams dashboard.

**Architecture:** This is frontend only: `Sidebar.tsx` and `NarrowBar.tsx` split `props.dashboards` into home, rest-of-platform and user lists. Home is found by id `p:home` and the user's dashboards by `origin === "user"`. The engine order and the landing logic are untouched. The tiles are restyled in `styles.css`. The sample-repo removal ripples into the engine fixture tests.

**Tech Stack:** SolidJS, vitest + @solidjs/testing-library, plain CSS tokens, Rust engine tests (`cargo test`).

**Spec:** `docs/superpowers/specs/2026-12-14-sidebar-one-list-design.md`

## Global Constraints
- **Branch:** `t047-sidebar-one-list`. Commit at the end of each task; push only when the user asks.
- **Home:** it is the dashboard with id `p:home`, never a user dashboard. When it is absent, nothing is pinned.
- **Order:** Home, then the Dashboards group (the other platform dashboards in engine order, then the user's in engine order, then **+ New dashboard**), then Catalog, then the footer.
- **Headings:** "Platform" and "Mine" go away. The one group heading is "Dashboards"; Catalog keeps its own.
- **Marks:**
  - The accessible name of a user dashboard ends with " (your dashboard)".
  - The rail tooltip for it reads `<title> · your dashboard`.
  - Its visual mark is the outlined tile only.
- **Tile colours:** the outlined tile uses `--surface` fill with `--accent` border and letter. Use tokens only; it must work in both themes.
- **Glyphs:** the Home glyph is a drawn SVG (14px, `stroke="currentColor"`, stroke-width 1.5, round caps), like `CatalogIcon`. Never a text glyph.
- **Unchanged:** the landing ★ still marks `props.landing` on whichever item it is, including the pinned Home.
- **Formatting:** no formatter; hand-format at about 120 columns. `npx prettier --print-width 120` only as a check.
- **No hand edits** to `app/src/bindings.ts`.

## Review Focus
1. **Landing set to a user dashboard:** the engine moves it first in `dashboards`. Home must still be pinned first, and that dashboard must stay among the user's (after the platform ones). Task 1 test `home_stays_first_when_a_user_dashboard_is_landing`.
2. **No `p:home` in the platform repo:** nothing is pinned, and the Dashboards group lists every platform dashboard. Task 1 test `no_home_pins_nothing`.
3. **Home is current and landing:** the pinned item carries `aria-current="page"` and the landing cue. Task 1 test `pinned_home_keeps_current_and_landing`.
4. **Rail:** a user dashboard's tooltip names it as yours, and Home's tooltip says "Home". Task 1 test `rail_tooltip_names_your_dashboard`.
5. **Only Home on the platform, no user dashboards:** the Dashboards group still renders, holding just **+ New dashboard**. Task 1 test `dashboards_group_keeps_new_dashboard_with_only_home`.

---

### Task 1: Sidebar — pinned Home, one Dashboards group, outlined tile

**Files:**
- Modify: `app/src/components/Sidebar.tsx`, `app/src/styles.css` (sidebar section), `app/DESIGN.md` (Sidebar section)
- Test: `app/src/components/Sidebar.test.tsx`

**Interfaces:**
- Produces: CSS class `nav-mono mine` (outlined tile) and the `HomeIcon` component, both exported from `Sidebar.tsx` so `NarrowBar` can reuse them. Also the helper `export function splitDashboards(list: DashboardView[]): { home?: DashboardView; platform: DashboardView[]; mine: DashboardView[] }` in `Sidebar.tsx`:
  - `home` is the item with id `p:home`;
  - `platform` holds the other `origin === "platform"` items, in list order;
  - `mine` holds the `origin === "user"` items, in list order.
- Markup:
  - one `<nav aria-label="Dashboards">` placed **before** the Catalog nav;
  - inside it, the Home item in its own `<ul class="plain">` first, then `<h2 class="nav-heading">Dashboards</h2>` (sr-only in rail), then a `<ul>` with the platform items, the user items and **+ New dashboard**.
  - The labels "Platform dashboards" and "Your dashboards" no longer exist.
- Rail tooltip: `showTip` uses the element's `data-tip` attribute when present. User items set `data-tip={\`${title} · your dashboard\`}`.

- [ ] **Step 1: Rewrite the grouping tests first.** In `Sidebar.test.tsx`:
  - replace `platformNav`/`mineNav` with `const dashNav = () => screen.getByRole("navigation", { name: "Dashboards" })`;
  - replace `groups_platform_and_mine` with `one_dashboards_group_home_pinned_first`:
    - with `list = [p:home Home, p:ops Ops, u:1 My work]`, `labels(dashNav())` equals `["Home", "Ops", "My work", "New dashboard"]`;
    - `dashNav()` has a heading "Dashboards";
    - no heading named "Platform" or "Mine" exists;
    - with `catalog` passed, `dashNav()` precedes the Catalog nav;
  - add `your_dashboard_is_named_and_outlined`:
    - `getByRole("button", { name: "My work (your dashboard)" })` has a `.nav-mono.mine` tile;
    - the Ops button's tile has no `mine` class;
  - add `home_has_a_drawn_glyph`: the Home button's `.nav-mono` contains an `svg` and no letter text;
  - add the five Review Focus tests by name:
    - `home_stays_first_when_a_user_dashboard_is_landing`: list `[u:1, p:home, p:ops]` with landing `u:1` gives labels `["Home", "Ops", "My work", "New dashboard"]`;
    - `no_home_pins_nothing`: list `[p:ops, u:1]` gives labels `["Ops", "My work", "New dashboard"]`, and no button is named "Home";
    - `pinned_home_keeps_current_and_landing`: current and landing `p:home` give Home `aria-current="page"` and a name matching `/Home.*Landing dashboard/`;
    - `rail_tooltip_names_your_dashboard`: in rail mode, focusing My work shows a tooltip with text "My work · your dashboard", and focusing Home shows "Home";
    - `dashboards_group_keeps_new_dashboard_with_only_home`: list `[p:home]` gives labels `["Home", "New dashboard"]`.
  - Update the other tests that use `mineNav`/`platformNav`, the "Platform" heading in rail, or the exact name "My work": `new_dashboard_lives_under_mine` becomes `new_dashboard_is_last_in_dashboards`; `rail_labels_reachable_by_accessible_name` checks the "Dashboards" heading.
  - The `labels()` helper reads `.nav-label`, so New dashboard's label is "New dashboard".
- [ ] **Step 2: Run and see it fail.**
  - Run: `cd app && npx vitest run src/components/Sidebar.test.tsx`
  - Expected: the new and renamed tests FAIL (no "Dashboards" nav, no `mine` tile); the rail Catalog tests still pass.
- [ ] **Step 3: Implement.**
  - Add `splitDashboards`, `HomeIcon` (a drawn house: roof polyline and body; same stroke style as `CatalogIcon`), and the markup and `data-tip` above to `Sidebar.tsx`.
  - The `item` renderer adds the `mine` class and the sr-only `" (your dashboard)"` for user dashboards, and renders `HomeIcon` in the tile for the `p:home` item.
  - In `styles.css`, add a `.nav-mono.mine` rule (`background: var(--surface); border-color: var(--accent); color: var(--accent);`) with a one-line comment citing the spec.
  - Update the sidebar comment block in `Sidebar.tsx` to describe the new order.
- [ ] **Step 4: Run and see it pass.**
  - Run: `cd app && npx vitest run src/components/Sidebar.test.tsx && npx vitest run && npx tsc --noEmit`
  - Expected: all pass; tsc prints nothing.
  - If another test file names "Platform dashboards", "Your dashboards", "Platform"/"Mine" headings or an exact user-dashboard name, update it to the new names in this step. Check with `grep -rn -e "Platform dashboards" -e "Your dashboards" app/src`.
- [ ] **Step 5: Docs.**
  - In `app/DESIGN.md` § Sidebar, replace the Platform/Mine description with the pinned Home, the one Dashboards group, the order, and the outlined tile ("yours"), and describe Home's drawn glyph.
  - Keep the Rail Catalog bullet.
- [ ] **Step 6: Commit.** `git add app/src/components/Sidebar.tsx app/src/components/Sidebar.test.tsx app/src/styles.css app/DESIGN.md` (plus any test file touched in Step 4), then `git commit -m "feat(app): one Dashboards list under a pinned Home; your dashboards get an outlined tile (T-047)"`.

### Task 2: NarrowBar — same order and marks

**Files:**
- Modify: `app/src/components/NarrowBar.tsx`
- Test: `app/src/components/NarrowBar.test.tsx`

**Interfaces:**
- Consumes: `splitDashboards`, `HomeIcon` and the `.nav-mono.mine` class from Task 1.

- [ ] **Step 1: Write the failing test** `menu_lists_home_dashboards_then_catalog`. Open the menu with the dashboards `[p:home Home, p:ops Ops, u:1 My work]` and a catalog. Assert:
  - the menu's headings, in order, are `["Dashboards", "Catalog"]`;
  - the first menu-item is "Home";
  - a button named "My work (your dashboard)" exists and holds a `.nav-mono.mine` tile;
  - no "Platform" or "Mine" heading exists.
  - Update the existing tests that assert the old headings or order.
- [ ] **Step 2: Run and see it fail.**
  - Run: `cd app && npx vitest run src/components/NarrowBar.test.tsx`
  - Expected: the new test FAILS on the heading order.
- [ ] **Step 3: Implement.**
  - Rebuild the menu in this order: Home item (with `HomeIcon` tile), "Dashboards" heading, the platform items, the user items, New dashboard, then the Catalog heading and kinds, then the Sync/Settings list.
  - Dashboard menu-items gain the same leading `nav-mono` tile as the sidebar (`mine` for user dashboards, letter for platform ones) and the sr-only " (your dashboard)".
- [ ] **Step 4: Run and see it pass.**
  - Run: `cd app && npx vitest run && npx tsc --noEmit`
  - Expected: all pass.
- [ ] **Step 5: Docs.** In `app/DESIGN.md`, change the "Narrow top bar" bullet to the new menu order.
- [ ] **Step 6: Commit.** `git commit -m "feat(app): narrow bar menu follows the sidebar: Home, Dashboards, Catalog (T-047)"`

### Task 3: Remove the sample Teams dashboard

**Files:**
- Delete: `examples/platform-repo/dashboards/teams.yaml`
- Modify: `crates/pharos-engine/tests/dashboards.rs` (the asserts at about lines 103, 273, 286, 292, 297 and 303), `crates/pharos-engine/tests/sync.rs` (lines 48 and 108)
- Also check: any doc or demo naming the Teams dashboard, with `grep -rn -i "teams" README.md docs/demos examples --include=*.md`. A mention of the *Teams catalog kind* stays.

- [ ] **Step 1: Delete the file and update the expectations first.** Remove `"teams"` / `"p:teams"` from each listed assert:
  - `["home", "alpha", "cluster", "zulu"]`;
  - `["p:home", "p:cluster", "u:1"]`;
  - `["cluster", "home"]`;
  - and so on.
  - Check that no widget is now orphaned in a way that breaks lint: `team-directory` and `service-catalog` may still be used elsewhere. If one was only on that dashboard, keep the widget; an unused widget is allowed.
- [ ] **Step 2: Run.**
  - Run: `cargo test -p pharos-engine && cargo run -p pharos-cli -- lint examples/platform-repo`
  - Expected: tests pass; lint reports no errors.
  - If an insta snapshot or another test names `teams`, update it and review the `git diff`.
- [ ] **Step 3: Write the demo** `docs/demos/t047-sidebar-one-list.md`:
  1. Sync the sample repo.
  2. The sidebar reads Home, then DASHBOARDS (Cluster), then CATALOG.
  3. Create a dashboard: it appears after Cluster with the outlined tile.
  4. Star it as landing and restart: Home is still first.
  5. In rail mode, the tooltip reads "<title> · your dashboard".
  6. Narrow the window below 900px and open the menu: same order and tiles.
  7. Check dark mode.
- [ ] **Step 4: Full verification.**
  - Run: `cargo fmt --all --check && cargo test && cd app && npx vitest run && npx tsc --noEmit`
  - Expected: all green.
- [ ] **Step 5: Commit.** `git add -A examples/platform-repo/dashboards crates/pharos-engine/tests docs/demos/t047-sidebar-one-list.md` (plus any doc touched), then `git commit -m "chore(examples): drop the Teams dashboard; Catalog › Teams covers it (T-047)"`.
