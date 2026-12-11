# Command Palette (T-012) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ⌘K / Ctrl+K opens a palette that jumps to a catalog entity's page (services first), a dashboard, or runs an app action.

**Architecture:** Frontend-only search (approach A): a pure ranking module over the entities and dashboards Home already loads, recents in localStorage per source URL, a `CommandPalette` component mounted once in `Home`. One small read-only engine command, `my_team`, returns the user's team as a normalised group ref so "yours" uses the engine's D-054 semantics without re-implementing them in TS.

**Tech Stack:** SolidJS, @solidjs/router, vitest + @solidjs/testing-library; Rust engine (rusqlite), Tauri 2 + tauri-specta (=2.0.0-rc.26).

**Spec:** `docs/superpowers/specs/2026-12-11-command-palette-design.md`

## Global Constraints
- `app/src/bindings.ts` is generated — never hand-edit; `cargo test` regenerates it. New command derives `specta`.
- The new command takes **no arguments** from the frontend.
- `crates/pharos-engine` must not depend on Tauri.
- No `prompt()`/`alert()`; in-app dialogs only.
- Recents: localStorage only, max 8 refs, scoped per source URL, never sent to the engine.
- Search fields: entity `name` and `title`; dashboard label (`metadata.title ?? metadata.name`); action label. Nothing else.
- Kind order within a tier: component > api > system > resource > domain > group > user > any other kind.
- Result list capped at 50.
- Shortcut: Cmd+K or Ctrl+K, blocked in text fields and while any dialog is open (same guard as the sidebar's Cmd+\).
- Lint gate before each commit: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `npm run typecheck -w app`.

## Review Focus
1. **A recent ref that left the catalog after a sync** — skipped silently in the empty-query list, never a dead row. (Task 2 test.)
2. **Catalog/dashboards refetch while the palette is open** (a Sync now finishes) — the active row stays in range; no crash, no stale highlight past the end. (Task 4 test.)
3. **Query with case and surrounding spaces** (`"  Pay "`) — trimmed, case-insensitive, same results as `pay`. (Task 2 test.)
4. **⌘K typed inside a text field or while another dialog (sync review, New dashboard) is open** — nothing opens. (Task 5 test.)
5. **Non-default namespace and same name across kinds** (`component:billing/payments`, `system:default/payments`) — both listed with distinct kind labels; Enter navigates to `/e/component/billing/payments`. (Task 5 test.)

---

### Task 1: Engine `my_team` + Tauri command

**Files:**
- Modify: `crates/pharos-engine/src/lib.rs` (next to private `fn team`, ~line 1456)
- Modify: `src-tauri/src/commands.rs` (next to `entity_sections`), `src-tauri/src/lib.rs` (`collect_commands!`)
- Test: `crates/pharos-engine/tests/entity_views.rs`
- Regenerated: `app/src/bindings.ts`

**Interfaces:**
- Produces: `Engine::my_team(&self) -> Result<Option<String>>`; TS `commands.myTeam(): Promise<Result<string | null, IpcError>>`. Value is the normalised group ref, e.g. `"group:default/payments-team"`, comparable with `EntitySummary.owner` by string equality (that is exactly what `views::is_mine` does).

- [ ] **Step 1: Write failing tests** in `entity_views.rs`, reusing `fixture()` / `with_team()`:
  - `my_team_is_the_normalised_group_ref`: `with_team` → `engine.my_team().unwrap() == Some("group:default/payments-team".into())`; and `engine.list_entities(&Default::default())` contains `ODD` with `owner.as_deref() == Some("group:default/payments-team")` (pins the equality the frontend relies on).
  - `my_team_is_none_without_a_team`: `f.synced_engine().my_team().unwrap() == None`.
  - `my_team_is_none_for_an_invalid_ref`: set input `team` to a value `parse_ref` rejects (take one from pharos-manifest's `parse_ref` tests) → `None`.
- [ ] **Step 2:** `cargo test -p pharos-engine --test entity_views my_team` → FAIL (no method `my_team`).
- [ ] **Step 3:** Implement `pub fn my_team`: `self.team()?` then `parse_ref(&t, Some(EntityKind::Group), "default").ok().map(|r| r.to_string())`. Doc comment: "The user's team as a group ref, for the palette's 'yours' marker; None when unset or invalid (as is_mine)." Add Tauri `#[tauri::command] #[specta::specta] pub async fn my_team(state) -> CmdResult<Option<String>>` via `with_engine`; register in `collect_commands!`.
- [ ] **Step 4:** `cargo test` → PASS, and `git diff app/src/bindings.ts` shows only `myTeam` added.
- [ ] **Step 5:** Commit `feat(engine): my_team command for the palette (T-012)`.

### Task 2: Ranking module

**Files:**
- Create: `app/src/palette.ts`, Test: `app/src/palette.test.ts`

**Interfaces:**
- Produces:
```ts
export type ActionId = "sync" | "refresh" | "new-dashboard" | "settings" | "toggle-sidebar" | "theme-light" | "theme-dark" | "theme-system";
export type PaletteItem =
  | { type: "entity"; ref: string; kind: string; name: string; title: string | null; mine: boolean }
  | { type: "dashboard"; id: string; label: string }
  | { type: "action"; id: ActionId; label: string };
export const ACTION_LABELS: Record<ActionId, string>; // "Sync now","Refresh all","New dashboard","Settings","Toggle sidebar","Theme: Light","Theme: Dark","Theme: System"
export function matchTier(query: string, text: string): 1 | 2 | 3 | 4 | 5 | null; // query already trimmed+lowercased
export function rankPalette(query: string, items: PaletteItem[], recent: string[], limit?: number /* 50 */): PaletteItem[];
```

- [ ] **Step 1: Failing tests** (fixture: `payment-service` (component, mine), `payment-gateway` (component), `payout-worker` (component), `payments` (system), `payments-api` (api), `team-payments` (group), `component:billing/payments` (component), dashboard `Payments overview`, all actions):
  - `matchTier`: `("pay","pay")→1`, `("pay","payment-service")→2`, `("serv","payment-service")→3`, `("ment","payment-service")→4`, `("pmtsvc","payment-service")→5`, `("xyz","payment-service")→null`.
  - tier beats boosts: query `payments` → exact `payments` items (both kinds) before `payments-api`.
  - within a tier: recent first, then mine, then kind order — query `pay` with `recent=["component:default/payout-worker"]` → `payout-worker` (recent), `payment-service` (mine), `component:billing/payments` (component, shorter label), `payment-gateway`, `payments-api` (api), `payments` (system), then dashboard `Payments overview`. (`team-payments` is tier 3 — word-prefix after `-` — so after every tier-2 item.)
  - title matches: an entity with name `svc-17` and title `Ledger` is found by `led`; best tier of name/title wins.
  - query `"  Pay "` returns the same list as `pay` (Review Focus 3).
  - empty query: up to 8 recent entities newest first, then all actions in ACTION_LABELS order; a recent ref absent from `items` is skipped (Review Focus 1); no dashboards.
  - `limit`: 60 matching items → 50 returned.
  - actions are searchable: `them` → the three theme actions; `sync` matches "Sync now" only if the caller passed it in `items`.
- [ ] **Step 2:** `npm test -w app -- palette.test` → FAIL (module missing).
- [ ] **Step 3:** Implement. Sort key: `[tier, groupRank, recentIdx|∞, mine?0:1, kindRank, label.length, label]` where groupRank entity=0, dashboard=1, action=2. Word-prefix = starts right after `-`, `_`, `.`, `/` or space. Fuzzy = query chars in order.
- [ ] **Step 4:** test → PASS; typecheck clean.
- [ ] **Step 5:** Commit `feat(app): palette ranking (T-012)`.

### Task 3: Recent entity pages

**Files:**
- Modify: `app/src/palette.ts`, Test: `app/src/palette.test.ts`

**Interfaces:**
- Produces: `loadRecent(sourceUrl: string): string[]`, `pushRecent(sourceUrl: string, ref: string): string[]` (returns the new list). Key: `"pharos.recentEntities:" + sourceUrl`.

- [ ] **Step 1: Failing tests:** push a,b,a → `["a","b"]`; 10 pushes → length 8, newest first; two URLs don't share lists; malformed JSON / non-array / non-string entries → `[]` or filtered; `localStorage.getItem` throwing → `[]` and `pushRecent` doesn't throw.
- [ ] **Step 2:** run → FAIL. **Step 3:** implement (pattern: `catalog.ts` `loadFilter`). **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(app): recent entity pages per source (T-012)`.

### Task 4: `CommandPalette` component (+ Dialog options, shared shortcut guard)

**Files:**
- Modify: `app/src/components/Dialog.tsx` (+ `Dialog.test.tsx`)
- Create: `app/src/shortcuts.ts` (move `shortcutBlocked` from `Sidebar.tsx`, exported; Sidebar imports it)
- Create: `app/src/components/CommandPalette.tsx`, `CommandPalette.test.tsx`
- Modify: `app/src/styles.css`, `app/DESIGN.md` (new "Command palette" entry)

**Interfaces:**
- Consumes: `PaletteItem`, `rankPalette` (Task 2); `kindLabel` (`catalog.ts`).
- Produces:
  - `Dialog` gains optional `actions?`, `hideTitle?: boolean` (h2 gets `sr-only`), `class?: string` (added to `.dialog`), `initialFocus?: () => HTMLElement | undefined` (focused instead of the box). Existing behaviour unchanged when omitted.
  - `export function shortcutBlocked(e: KeyboardEvent): boolean` in `shortcuts.ts`.
  - `export function CommandPalette(props: { open: boolean; onClose: () => void; items: PaletteItem[]; recent: string[]; onPick: (item: PaletteItem) => void })` — title "Command palette" (hidden); `<input role="combobox" aria-expanded aria-controls aria-activedescendant placeholder="Jump to a service, dashboard or action…">`; `<ul role="listbox">` of `role="option"` rows: label (`title ?? name` for entities), kind label (`kindLabel(kind)` / "Dashboard" / "Action"), "yours" when `mine`, "recent" when ref ∈ `recent`. Query resets to "" on each open.

- [ ] **Step 1: Failing tests:**
  - Dialog: with `initialFocus` the given element has focus; `hideTitle` keeps the accessible name.
  - Palette: opens with input focused and empty-query list (recents then actions); typing `pay` shows ranked rows; ArrowDown/ArrowUp move `aria-selected` (wrapping); Enter calls `onPick` with the active item then `onClose`; click on a row picks it; Esc calls `onClose`; no matches → "No matches" text and Enter does nothing.
  - Review Focus 2: with active index 5, re-render with `items` shrunk to 2 → active is the last row, Enter picks it.
- [ ] **Step 2:** `npm test -w app -- CommandPalette Dialog` → FAIL.
- [ ] **Step 3:** Implement; ranking via `createMemo(() => rankPalette(query(), props.items, props.recent))`; active index clamped in a memo. Styles: Harbour Light tokens (D-036), dialog ~560px wide anchored near the top, rows with kind label right-aligned. DESIGN.md: anatomy, keys, markers.
- [ ] **Step 4:** tests PASS; full `npm test -w app` still green (Sidebar uses moved guard).
- [ ] **Step 5:** Commit `feat(app): command palette component (T-012)`.

### Task 5: Wire into Home

**Files:**
- Modify: `app/src/screens/Home.tsx`, `app/src/components/DashboardEditor.tsx`
- Test: `app/src/screens/Home.test.tsx` (add `myTeam` to the `vi.mock` commands)

**Interfaces:**
- Consumes: `commands.myTeam` (Task 1), `rankPalette`/`ACTION_LABELS`/`loadRecent`/`pushRecent` (Tasks 2–3), `CommandPalette`, `shortcutBlocked` (Task 4), `entityPath` (`catalog.ts`), `toggleSidebar`, `setTheme`.
- Produces: `export function NewDashboardDialog(props: { open: boolean; onClose: () => void; onCreated: (d: DashboardView) => void })` in DashboardEditor.tsx; `NewDashboardButton` uses it.

- [ ] **Step 1: Failing tests** in Home.test (synced source, `listEntities` returning the Task 2 fixture entities, `myTeam` → `"group:default/payments-team"` with `payment-service` owned by it):
  - Cmd+K opens the palette; Ctrl+K too; typing `pay` + Enter on `payment-service` → history at `/e/component/default/payment-service`.
  - Visiting `/e/component/default/payment-gateway` (any route) then opening the palette → that row first, marked "recent"; localStorage key is `pharos.recentEntities:/tmp/platform`.
  - `payment-service` row shows "yours"; with `myTeam` rejecting, no "yours" and the palette still works.
  - Review Focus 5: `component:billing/payments` → Enter navigates to `/e/component/billing/payments`.
  - Review Focus 4: Cmd+K with focus in an `<input>`, or while the sync review / New dashboard dialog is open → no palette.
  - Actions: "Refresh all" → `listDashboards` called again (widgets version bump); "New dashboard" → the New dashboard dialog opens; "Settings" → `/settings`; "Theme: Dark" → `document.documentElement.dataset.theme === "dark"`; "Sync now" absent while a plan is pending.
- [ ] **Step 2:** `npm test -w app -- Home.test` → FAIL.
- [ ] **Step 3:** Implement in Home: `paletteOpen` signal; document keydown (Cmd/Ctrl + `k`, not `shortcutBlocked`) with cleanup; `[team] = createResource(widgetsVersion, () => unwrap(commands.myTeam()).catch(() => null))`; `recent` signal from `loadRecent(props.source.url)`, updated by an effect calling `pushRecent` whenever `onEntity() && !neverSynced()` and `entityRef()` changes; items = entities (`mine: !!team() && e.owner === team()`) + dashboardList + actions (include `sync` only when `!neverSynced() && !plan() && !busy()`); `onPick` dispatch: entity → `navigate(entityPath(ref))`, dashboard → `openDashboard`, sync → `sync()`, refresh → `setWidgetsVersion(v => v + 1)`, new-dashboard → open `NewDashboardDialog` (Home-owned, `onCreated`), settings → `navigate("/settings")`, toggle-sidebar → `toggleSidebar()`, theme-* → `setTheme`.
- [ ] **Step 4:** Home tests PASS; `npm test -w app`, `npm run typecheck -w app` green.
- [ ] **Step 5:** Commit `feat(app): command palette in Home (T-012)`.

### Task 6: Demo + docs

**Files:**
- Create: `docs/demos/slice-12-command-palette.md` (format: copy `docs/demos/slice-16-entity-sections.md`)
- Modify: `docs/restart-plan.md` §5 row 12 demo cell → "⌘K → type a service name → its entity page opens" (note: widget focus dropped, see spec)

- [ ] **Step 1:** Write the demo against `examples/platform-repo` (with team set in Settings): ⌘K empty list; type part of the example service name → Enter → entity page; reopen → it's first, "recent"; "yours" on a team-owned service; Refresh all; Theme: Dark; Esc returns focus; ⌘K inside a text field does nothing.
- [ ] **Step 2:** Full gate: `cargo test`, `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `npm test -w app`, `npm run typecheck -w app` — all green, `git diff --exit-code app/src/bindings.ts` clean after `cargo test`.
- [ ] **Step 3:** Commit `docs: slice 12 demo, restart-plan row (T-012)`. The demo is run by the user in the real app (`npm run dev`).
