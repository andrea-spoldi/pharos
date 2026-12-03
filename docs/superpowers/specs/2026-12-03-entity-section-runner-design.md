# T-036b — Entity section runner, IPC, scheduler, minimal render

Date: 2026-12-03 · Session S-026 · Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (Slice B, "Section runner (IPC)") · Builds on T-036a (D-051, `docs/superpowers/specs/2026-12-03-entitypage-templating-design.md`).

## Split (S-026)

Planning found that the app never stores entity pages: `plan_sync` keeps widgets, dashboards and the catalog only. Storing them (migration, sync-plan line, up-to-date check) joins the backend, and the task is split:
- **T-036b (backend):** section lint, page matching, entity-page storage with its sync-plan line, `entity_sections`/`run_entity_section` and their Tauri commands.
- **T-036c (UI):** the shared card refactor, sections on the entity page, their refresh scheduler.

**Entity-page storage (my call).** Migration 008 adds `entity_pages (source_id, name, file, manifest)` like `dashboard_templates`, replaced in the `store_snapshot` transaction. `SyncPlan.entity_pages: Changes` is diffed like dashboards, counted by `is_up_to_date` and by the Home mirror, and shown as an "Entity pages" line in Sync review and the Home changelog. The first sync after upgrade lists every page as added.

## T-036c addendum (S-027)

**Missing entity fields (user: option a).** Availability also covers entity fields. `needed_fields(widget)` (manifest) lists every `{{ entity.<field> }}` in the widget's source strings. `EntitySectionView` gains `missing_fields`: needed optional fields (`title`, `owner`, `system`, `lifecycle`, `type`) the entity lacks or has empty. `name`, `namespace`, `kind` and `ref` are always present. A section is available only when both `missing_annotations` and `missing_fields` are empty; `run_entity_section` refuses otherwise. `SectionUnavailable` gains `fields` next to `missing` (annotations). Recorded as D-053 together with the UI below.

**UI (approach A, my calls on the details).**
- `WidgetFrame` gains an optional `run: { key: string; fetch: () => Promise<WidgetData> }`. Without it, the frame builds today's `runPlacement(dashboardId, path)` and key from `slot`, so dashboards don't change. `Run` takes `key` and `fetch` instead of `slot`.
- A `flow` flag lays a frame out as `grid-column: span w` with automatic height, with no fixed x, y or row. A `heading` override shows the section title instead of the widget's.
- For sections, the needs-setup branch for placement inputs (unreachable after lint) says "This section's widget needs X, which a section can't set; ask your platform team". The user-input and secret branches keep **Open Settings**, since those are fixable.
- `EntitySections` (in `EntityPage.tsx` or its own component) loads `entitySections(ref)` keyed on `(ref, version)`. It renders the sections that are `enabled` with both missing lists empty, in template order, in a `.entity-sections` 12-column grid below the baseline. It uses one column under 900px and its own `createRefreshScheduler` in a `RefreshContext`, disposed on cleanup. `onApproved` reloads the sections. Nothing renders when there's no page or no visible section. A failed `entitySections` call shows a small inline error and leaves the baseline alone.
- Each section card runs `runEntitySection(ref, id)` with key `["entity", ref, id]`.
- Groups (`section.group`) and descriptions aren't shown yet; that's T-037b's panel.

## Intent

An entity page shows the platform team's sections below the fixed baseline (About, Ownership & relations). Each section is an ordinary widget run for that entity. This task makes sections run and render; choosing which ones are on (preferences, Customize panel) is T-037a/T-037b. Until then the effective set is the page's `default: on` sections.

## Goals

- `entity_sections(ref)` and `run_entity_section(ref, section_id)` IPC. The frontend names an entity and a section id, nothing else.
- Sections render as the same cards dashboards use (status, Needs approval with Approve, Needs setup, errors, refresh, every view), on a 12-column grid using each section's `width`; one column under 900px.
- The refresh scheduler covers visible sections like placements (one scheduler per mounted entity page).
- The T-036a deferred minors: non-runnable section widgets, missing annotations, case-insensitive page matching, `when.annotation` key syntax.

## Non-goals

- Preferences, scopes, presets, Customize panel, New badges (T-037a/T-037b).
- Row-fill layout (T-037b), drag/resize on entity pages (never in v1).
- Skipping section-only widgets in the sync review (T-037a). Until then the review still asks about them.
- Example sections, docs, the slice 16 demo (T-038).

## Anti-goals

- Anything executable, a URL, a path or a widget name crossing IPC for a section run.
- A section that runs only to fail for a reason the engine could have known (missing annotation, unset widget input).
- A second card implementation that drifts from dashboards.

## Approaches

- **A. Reuse the dashboard card (chosen).** `entity_sections` returns each section with the same `PlacementView` a dashboard card gets, plus section fields; `WidgetFrame`/`Run` take the fetch as a function and a scheduler key instead of building `runPlacement(dashboardId, path)` themselves. Costs a refactor of the shared card under the dashboard tests; buys every state and view in sections from day one, and one card for T-037b to extend.
- **B. Separate section card (rejected).** Leaves dashboards untouched but copies approval, setup, error and refresh handling; the copies drift, and T-037b would maintain both.

## Decided

**Which widgets a section may use (user: option a).** Lint error `invalid-section-widget` at `spec.sections[i].widget` when the widget is a container (`spec.widgets` non-empty) or declares a widget input with no `default`, unless it says `required: false` and only command args use it (a section has nowhere to set it; the rule mirrors the engine's missing-input check, widened after the final review). Static widgets (no source) are allowed and render their content.

**Page matching (my call).** The page for an entity: `for.kind` equals the entity kind ignoring case, and `for.type` (when set) equals `spec.type` ignoring case; a page with a matching `type` wins over one without. Same comparison the `duplicate-entity-page` lint uses. No page → no sections (the baseline only).

**Availability (my call).** A section's `missing_annotations` = `when.annotation` plus every `{{ annotations.<key> }}` the widget's source templates reference, keeping those the entity lacks or has empty. Available ⇔ that list is empty. Derived by the engine; the frontend never decides.

**`when.annotation` syntax (my call).** Lint `invalid-annotation-key` when the key fails the template parser's annotation-key rule (`[A-Za-z0-9._/-]`, non-empty), reusing that rule.

**IPC (my call on shape).**
- `entity_sections(ref) -> EntitySections { page: Option<String>, sections: Vec<EntitySectionView> }`, `EntitySectionView { id, title, group, description, width, default_on, enabled, missing_annotations, needs: Capabilities, placement: PlacementView }`. `placement` carries status (from the same `placement_status` check, with a synthetic placement of `w = width`, no inputs), manifest and `reads`; `needs` is the widget's derived capabilities (hosts, executables, secrets) for T-037b's needs line. `enabled` = `default_on` until T-037a.
- `run_entity_section(ref, section_id) -> WidgetData`: re-resolves the page, refuses an unknown section (`UnknownSection`), an unavailable one (`SectionUnavailable`) or one not enabled (`SectionOff`), then runs as `run_widget_for_entity` (approval enforced). New engine errors map to `notRunnable`, `BadRef`/`UnknownEntity` as today.

**Frontend (my call).** `Run` takes `fetch: () => Promise<WidgetData>` and `refreshKey: string`; dashboards pass `runPlacement(dashboardId, path)` and their existing key. Entity page: a `Sections` block below the baseline renders available, enabled sections in template order as cards on the 12-column grid, inside its own `RefreshContext`, reloading on the sync version like the baseline. Unavailable and off sections are not shown (T-037b shows them dimmed in the panel). Needs-setup copy that says "This dashboard doesn't set" must not appear for sections; lint makes it unreachable, but the card gets a neutral wording for that branch.

**Decision to record:** D-052 (section runner, availability rule, section-widget lint, page matching).

## Left to the builder

Names of private helpers, test fixture layout (extend `tests/fixtures/entity-pages/` and the engine's entity test repo), CSS for the sections grid (reuse dashboard grid tokens).

## Security

- `run_entity_section` takes `(ref, section_id)` only; widget name, page and values come from the stored snapshot and catalog index.
- Approval enforced at run time via the shared `run_leaf` path (D-038), even for default-on sections.
- D-051 escaping unchanged.
