# T-035: Rename the dashboard "Customize" action to "Duplicate" (design)

Date: 2026-12-02. Task: T-035 (slice 15). Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (section "Rename the dashboard Customize to Duplicate").

## Intent
On dashboards, "Customize" makes a personal copy that no longer receives platform updates. In slice 16, "Customize" on entity pages will mean choosing what you see while updates keep flowing. One word must not mean two things, so the dashboard action becomes **Duplicate**.

## Decided with the user
**A full rename.** It covers:
- the button label;
- the IPC command (`customize_dashboard` → `duplicate_dashboard`, `commands.duplicateDashboard`);
- the engine method (`Engine::customize_dashboard` → `Engine::duplicate_dashboard`);
- test names, code comments, the README, current demo scripts, `restart-plan.md`'s design text, and `app/PRODUCT.md`.

The alternative, renaming only the label, was rejected: slice 16's entity Customize commands would sit next to an unrelated `customize_dashboard`.

## Goals
- The toolbar button reads **Duplicate**, with the tooltip "Make an editable copy of this dashboard" (unchanged). Its behaviour and visibility are unchanged: it shows on non-landing platform dashboards.
- No user-facing "Customize" remains on dashboards.
- Bindings are regenerated, never hand-edited.

## Non-goals
Behaviour changes, and the entity-page Customize (T-037b).

## Left as written
Dated records:
- migration 006's comment (migrations are not edited);
- the slice-history table rows in `restart-plan.md` §5;
- decision and completed records;
- older specs and plans.

`app/DESIGN.md` does not mention the button.
