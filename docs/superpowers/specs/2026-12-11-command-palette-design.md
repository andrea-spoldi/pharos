# Command palette (T-012, slice 12) — design

Date: 2026-12-11 · Session: S-033 · Size: small change (short design)

## Intent
Jump straight to a catalog entity's page — usually a service — without browsing the catalog.
The user always knows the name. Dashboards and a handful of app actions ride along.
Success: ⌘K, type a few letters of a service name, Enter, you are on its entity page.

## Goals
- ⌘K / Ctrl+K opens a palette over any Home screen (dashboards, catalog, entity page, settings).
- Results: catalog entities (all kinds), dashboards, actions.
- Empty query shows the last 8 opened entity pages, newest first.
- Keyboard-first: ↑/↓ move, Enter opens, Esc closes, focus returns to where it was.

## Non-goals
- Jumping to / focusing a placed widget (restart-plan's original demo line) — dropped until someone misses it.
- Searching description, owner, tags, system.
- Unplaced catalog *widgets*.
- Any backend search command.

## Anti-goals
- Fuzzy hits crowding out exact name matches.
- Results reordering under the cursor while typing the same query.
- The palette firing while a text field or another dialog has focus (same guard as the sidebar ⌘\).

## Approaches
- **A. Frontend-only (picked).** Palette reads the entity list and dashboards Home already loads
  (`listEntities({})`, `listDashboards()`), ranks with a pure TS function, recents in localStorage.
  No IPC/bindings change for search; instant; ranking in one unit-testable place. Whole catalog in memory — fine at platform-repo scale.
- B. Engine search command (SQL over catalog_entities). Scales further, but a new command, a round trip per keystroke,
  and ranking split between engine (text) and UI (recent/team).
- C. A with match-sorter/Fuse.js. Less code, but a new dependency and tiered boosts are awkward to express; fuzzy can outrank exact.

User picked A.

## Decided design
**Matching** — against entity `name` and `title` (dashboards: their label), case-insensitive.
Tiers: 1 exact, 2 prefix, 3 word-prefix (after `-`, `_`, `.`, space), 4 substring, 5 fuzzy (letters in order). No match → excluded.

**Ranking** (user pick C) — by tier first; within a tier:
recent entity pages (more recent first) > the user's team's entities > Component > API > System > Resource > Domain > Group > User;
then dashboards; then shorter name; then alphabetical (stable).
Actions match on their label and are listed after entities and dashboards in the same tier.

**Empty query** — last 8 entity pages opened (any route into `/e/...`, not only via the palette), then the actions list.
Recents: localStorage `pharos.recentEntities` (array of refs, max 8, scoped per source URL), written by EntityPage on open;
refs no longer in the catalog are skipped when shown. Never sent to the engine or repo.

**Actions** — Sync now (only when Home offers it: synced and no plan pending), Refresh all (re-run the current dashboard's widgets
without a git fetch, via Home's widgets version bump / refresh scheduler), New dashboard (opens the existing create dialog),
Settings, Toggle sidebar, Theme: Light / Dark / System.

**UI** — mounted once in `Home`; reuses the in-app `Dialog` (portalled, Esc, focus return) and `shortcutBlocked`.
Combobox pattern (`role="combobox"` input + `listbox`, `aria-activedescendant`). Each row: name, kind label, and
`yours` / `recent` markers. Result list capped (e.g. 50) for rendering. Narrow layout (<900px) works the same; the NarrowBar
gets no new button in v1 (keyboard only), DESIGN.md gets a Command palette entry.

**Team** — "the user's team" uses the same team and is-mine semantics as the engine (D-054).
The frontend has no global team today (it only arrives per entity in `entity_sections`).

## Left to the builder
- How the frontend gets the resolved team: a small read-only command returning the engine's team ref (derives specta, no
  frontend-supplied values — consistent with the security rules), or computing it from existing platform input reads.
  Prefer the command if mirroring D-054 in TS would duplicate logic.
- How Refresh all and New dashboard are triggered from the palette (lifting a signal out of Sidebar / Home is fine).
- Exact visual styling within Harbour Light (D-036).
- Demo: `docs/demos/slice-12-command-palette.md`, run in the real app against `examples/platform-repo`.
