# T-037c — Sync review skips widgets used only by sections that are off

Date: 2026-12-04 · Session S-029 · Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (Slice B, "Approval on enable") · Builds on T-037a (D-054).

## Intent

A sync review should ask the user to approve only what something on their screen will run. Widgets used only by entity sections that are off would otherwise ask for permissions the user may never need. They stay unapproved without asking. When the user turns such a section on, the section shows the existing Needs approval card with Approve.

## Goals

- The sync plan leaves out widgets used only by sections that are off, and they don't count toward needs-consent.
- Approving the sync never approves them.
- The review says, in one line, how many it skipped and why (user: option a).

## Non-goals

Customize panel (T-037b); approval UI inside sections (already exists: Needs approval card plus `approve_widget`); widgets used nowhere (still asked about, as today).

## Anti-goals

- The review hiding a widget that approving the sync still approves.
- Changing what dashboards see: `pending_approvals`, statuses and `merge_approval` behave exactly as before for every widget the plan doesn't skip.
- A skipped widget reappearing as new on every sync.

## Approaches

- **Engine computes the skip in `plan_sync` (chosen).** It filters `capability_changes` and exposes `skipped`. The review and consent stay consistent by construction.
- **Filter in the app (rejected).** What's shown would differ from what is approved, and the engine must decide about permissions.
- **Don't record skipped widgets as seen (rejected).** They would come back as new on every sync.

## Decided

**Used elsewhere (my call).** A widget is used elsewhere when any of these references it by name:
- a placement on a platform dashboard in the incoming repo, including nested placements;
- a user placement (the `placements` table, any dashboard or group);
- the `spec.widgets` of any container widget in the incoming repo.

The last case errs toward asking: a child of an unused container still counts as used.

**Section-only.** Referenced by at least one section of an incoming entity page and not used elsewhere.

**On (my call; errs toward asking).** A section is on when it has `default: on`, or any stored row for its page turns its id on: `entity_view_prefs` in any scope, or `entity_view_overrides` for any entity. Choices are read from storage for the current source.

**Skipped.** A section-only widget none of whose sections is on, and whose capability change has a non-empty `added`. Its entry is removed from `capability_changes` entirely, so its removals aren't shown either; they still take effect through `merge_approval`, as before. `needs_consent` is computed after filtering. `SyncPlan.skipped: Vec<String>` lists the names, sorted. `apply_sync` is unchanged: it approves only what remains listed, and `seen` records every declared capability, so a skipped widget is seen but not approved and isn't listed again until it changes. A plan with a non-empty `skipped` is never "up to date" (engine and Home mirror), so it's applied and `seen` catches up even at an unchanged commit (final review).

**Review line (my call on copy).** When `skipped` is non-empty, the review shows a muted line in its permissions area, even when nothing needs consent. The copy is "N widget(s) used only by entity sections you haven't turned on: you'll be asked when you turn one on." The widget names follow in a short list, so the user can see exactly what wasn't asked.

**Decision to record:** D-055.

## Left to the builder

Helper names and placement (a function in `sync.rs` taking pages, dashboards, containers, user widget names and stored on-ids is fine), exact markup of the review line, and fixtures (extend `entity_views.rs` or `sync.rs` tests with an http section widget).

## Security

Fewer automatic approvals, never more: the change only removes entries from what a sync approves. Run-time approval enforcement is unchanged.
