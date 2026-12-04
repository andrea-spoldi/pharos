# T-037a — Personal views engine

Date: 2026-12-04 · Session S-028 · Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (Slice B, "My team" and "Preferences") · Builds on T-036b/c (D-052, D-053).

## Intent

Each developer chooses which entity sections they see, without copying the platform team's template: a section the platform adds later still follows its default. Choices can differ between entities their team owns and everyone else's, with a per-entity exception. This task is the engine and IPC only; the Customize panel that writes these choices is T-037b, and the sync-review skip is T-037c.

## Goals

- "My team" from `spec.catalog.team`, and whether an entity is mine.
- Stored choices per page and scope, plus per-entity exceptions; the engine resolves the effective set used by `entity_sections` and enforced by `run_entity_section`.
- **New** flags for sections added since the user last opened Customize.
- IPC to save choices, exceptions and "seen".

## Non-goals

Customize panel, presets, badges in the UI (T-037b); sync review skipping unused section widgets (T-037c); env switcher and row filter (T-014).

## Anti-goals

- Storing a full copy of the template, so a new default-on section silently counts as off.
- A section id, scope or ref from the frontend reaching anything executable: choices are flags on ids the stored page already declares.
- Every section looking New on a first visit.

## Approaches (layering; user picked a)

- **a. Layers (chosen).** For each section: the per-entity exception, else the mine/others scope, else the "all" scope, else the section's `default`. "All" is a base the user can refine for their own team's entities. The panel (T-037b) writes "all" and clears the narrower scopes when the user picks *All components*.
- **b. Alternatives (rejected).** Use the mine/others choice when one is saved, else "all". Simpler to explain, but changing one section for your team means restating every other choice.

## Decided

**My team (my calls).**
- `CatalogSettings` gains `team: Option<String>`. Lint `invalid-catalog-team` at `spec.catalog.team` unless the value is exactly `{{ user.<key> }}` and `<key>` is a declared platform input.
- The team is that input's stored value, else its default. A stale enum value counts as unset.
- An entity is *mine* when its owner ref equals the team parsed as a ref with default kind Group and namespace `default` (the explorer's owner-filter parse). No team configured or set means there is only the "all" scope: mine/others rows are ignored, not deleted.

**Keyed by page, not kind (my call).** Choices are stored per entity page name. A typed page and an untyped page for the same kind have different sections, so keying by kind would mix their ids. This deviates from the parent spec's `kind` column.

**Storage (migration 009, my calls on shape).**
- `entity_view_prefs(source_id, page, scope ∈ {mine, others, all}, enabled JSON)`, PK `(source_id, page, scope)`. `enabled` is an object `{section id: bool}` holding only switched sections.
- `entity_view_overrides(source_id, page, entity_ref, enabled JSON)`, the same object shape. It is keyed by page too, so an entity that moves to another page doesn't carry its exception there (final review).
- `entity_view_seen(source_id, page, seen JSON)`, a list of section ids. The row exists once the user has opened Customize for that page.
- All three cascade on source delete. Ids the page no longer declares are ignored on read (in every layer, so `has_override` counts only declared ids) and dropped on the next write.

**Resolution.** `enabled = override[id] ?? scope[id] ?? all[id] ?? default_on`, where `scope` is mine or others and is skipped when there's no team. `run_entity_section` refuses with `SectionOff` on the effective value. Approval is still enforced at run time.

**New (my call).** A section is `new` when a seen row exists for the page and doesn't list the section.

**IPC (my calls on shape).** Every call takes the ref; the engine derives the page from the stored snapshot and catalog.
- `entity_sections(ref)` adds `team: Option<String>`, `mine: Option<bool>` (None when there's no team) and `has_override: bool`. Each section gains `new: bool`.
- `save_section_choices(ref, target: All | Mine | Others | Entity, enabled: map)` replaces that layer's map after dropping unknown ids. Saving `All` also clears Mine and Others for the page. Saving an empty `Entity` map deletes the exception. `Mine`/`Others` without a team is refused.
- `mark_sections_seen(ref)` stores the page's current section ids.

**Decision to record:** D-054.

## Left to the builder

Module and helper names (a `views.rs` beside `sections.rs` is fine), error variant names, and fixtures. Extend the engine entity test repo with a team input and a second owner.

## Security

Inputs are a ref, a scope enum and booleans keyed by ids the stored page declares. Nothing here runs a widget; the run path and approval are unchanged.
