# T-037b — Customize panel

Date: 2026-12-04 · Session S-030 · Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (Slice B, "Customize panel") · Mockup: `Pharos — entity page with personal sections.html` (repo root, untracked) · Builds on T-037a (D-054) and T-037c (D-055).

## Intent

A developer chooses which optional sections an entity page shows, for their team's components, other teams' components, all components, or one entity, without leaving the page. The engine already stores and resolves these choices (D-054); this task is the panel that writes them, following the mockup. Presets, the baseline-only hint and the row-fill layout are T-037d.

## Goals

- **Header:**
  - a **Customize · N on** button whose tooltip names the scope in use;
  - a "your team" chip in the title row when the entity is the user's.
- **The "Customize this page" drawer, top to bottom:**
  - Apply to;
  - Always shown (About, Ownership & relations);
  - sections grouped by `group`, each with a switch, title, description, needs line and badges (New, Needs approval); unavailable sections are dimmed with a disabled switch and the missing annotation or field;
  - the footer.
- **Switches apply immediately** (mockup), and the page behind updates.
- **Section cards** carry their group tag, and the baseline cards carry "Always shown" (mockup).
- **Switch styling is safe in dark mode.**
- **Layout:** the drawer pushes the page (400px) at 1280px and wider, and overlays without a backdrop below that. Esc closes it, focus moves in on open and returns to the button on close.

## Non-goals

Presets, the baseline-only hint and the row-fill layout (T-037d); approving from the panel (Approve stays on the section card); counts of matching components under each scope; secrets on the needs line (`Capabilities` holds hosts, executables and paths only).

## Anti-goals

- A switch that freezes today's defaults into the user's choices (rejected approach B).
- The app re-implementing the engine's layering. The switch shows the engine's resolved `enabled`, never a value the app computed.
- A second load of the same sections. The button, drawer and section cards share one `entitySections` result.

## Approaches (user picked A)

- **A. One-section save (chosen).** A new engine call sets one section in one scope. Each switch saves only that section, so untouched sections keep following the platform's defaults.
- **B. Whole scope per switch (rejected).** Needs no engine change, but writes every section's current state into the scope, so later default changes never reach the user.
- **C. Expose per-scope maps and merge in the app (rejected).** Puts more data across IPC and duplicates the layering logic in the app.

## Decided

**Engine (my calls on shape).** Add `Engine::set_section_choice(&mut self, entity_ref, target: ChoiceTarget, section_id, on: bool) -> Result<()>` and the Tauri command `set_section_choice`.
- It resolves the page like `save_section_choices`.
- An id the page doesn't declare → `UnknownSection`. `Mine` or `Others` without a team → `NoTeam`.
- It reads the target layer's stored map, sets `id → on` and writes the map back.
- For `All`, it also removes that id from the page's mine and others maps in the same transaction, so "All components" really covers every component for that section.

  This replaces D-054's "saving All clears Mine and Others", which wiped every team choice; `save_section_choices` keeps its behaviour for other callers. Record as D-056.

**Apply to (my calls).**
- **Options:**
  - with a team, the scope that applies (*Components my team owns*, subtitle "Owned by {team}", or *Other teams' components*, subtitle "Owned by other teams"), then *All components* ("Every component this page applies to"), then *Only {name}* ("An exception for this component");
  - without a team (`mine` null), only *All components* and *Only {name}*.

  Radio cards as in the mockup.
- **Preselected on open:** *Only* when `has_override`; else the team scope when `mine` isn't null; else *All*.
- **The radio sets which scope switches write to.** Choosing a scope writes nothing, with one exception: leaving *Only* while an exception exists deletes it (`save_section_choices(ref, entity, {})`), as the spec says. Choosing *Only* creates nothing until the first switch.

**Switch.** `set_section_choice(ref, selected scope, id, checked)`, then reload `entitySections`.
- The switch is disabled while its save runs.
- A failed save shows an inline `notice danger` in the drawer, and the switch reverts to the reloaded value.
- A section turned on appears on the page and runs. If its widget isn't approved, the card shows Needs approval with Approve, as it does already.

**Badges and lines.**
- **New:** `section.new`.
- **Needs approval:** the section is available and `placement.status` is `needsApproval`.
- **Needs line:** derived from `needs` and joined with " · ": "calls {host without scheme}" per host, "runs {exe}" per executable, "reads {path}" per path. With nothing to list, there is no line.
- **Unavailable:** "Not available: add the `{key}` annotation to this component" per missing annotation, and "Not available: this component has no {field}" per missing field.

**New and seen (my call).** Opening the drawer calls `markSectionsSeen(ref)` without reloading, so New badges stay visible while it's open. Closing it reloads, and they clear.

**Footer (mockup copy).**
- "**N** optional sections on · **M** make calls or run commands · **K** awaiting approval": on = enabled and available; M = on with non-empty `needs` and not awaiting approval; K = on and Needs approval. The K part is omitted when it's 0.
- Second line: "Sections that are off don't run: no calls, no commands, no approval or setup prompts.", plus " X available section(s) is/are off." when X > 0.

**Button.**
- Label "Customize" with a count badge "N on". It's shown only when the entity has a page.
- `aria-expanded` reflects the drawer.
- Tooltip:
  - *Only* in use: "Showing your view for {name} only";
  - mine true: "Your team owns this: showing your my team's components view";
  - mine false: "Owned by another team: showing your other teams' components view";
  - otherwise: "Showing your all components view".

**Switch styling.** Off: track `--surface-2` with an inset `--border` outline and a `--muted` knob. On: track `--accent` with an `--accent-fg` knob. Focus ring as elsewhere. Documented in DESIGN.md (impeccable document step).

**Decision to record:** D-056.

## Left to the builder

- Component split: e.g. a `Customize` drawer component, and a shared sections resource lifted into `EntityPage` or a small context, so header, drawer and `EntitySections` share it.
- Exact CSS within the mockup's look and `DESIGN.md` tokens.
- Test layout.

## Security

Only a ref, a scope enum, a section id the stored page declares and a boolean cross IPC. Running and approval are unchanged.
