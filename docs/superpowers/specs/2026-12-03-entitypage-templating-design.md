# T-036a: EntityPage kind and entity templating (design)

Date: 2026-12-03. Task: T-036a (slice 16, first half of T-036). Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (sections "T-035 — EntityPage templates…" and "Constraints for every task"). T-036b adds the stored pages, the section runner IPC, the scheduler and the minimal render.

## Intent
Platform teams add sections to entity pages with ordinary widgets that read the entity they're shown on, such as a GitLab project id from an annotation. Catalog text comes from many service repos and is treated as untrusted: it may fill URL paths and queries, command arguments and a file glob, but it never widens what a widget may touch. The approved hosts, executables and paths stay exactly what the literal manifest says.

## Goals
1. **`EntityPage` kind.** It's discovered under `spec.entityPages` in `pharos.yaml` (default `entity-pages/`, `*.yaml`/`*.yml`, top level). The YAML shape follows the parent spec:
   - `for: {kind, type?}`;
   - `sections[]`: `id`, `title`, optional `group`/`description`, `widget`, `width` (1..12, default 12), optional `when: {annotation}`, `default: on|off` (default off);
   - `presets[]`: `id`, `title`, optional `description`, `sections`.
   - `Repo` gains `entity_pages`.
2. **Lint**, each with its own code and a fixture test:
   - unique page names;
   - unique section ids and preset ids within a page;
   - presets name existing sections;
   - the section's widget exists;
   - width is in range;
   - at most one page per `kind`+`type` (a page with a `type` and one without may coexist; the typed one wins at runtime);
   - `when.annotation` is not empty;
   - `for.kind` is a catalog kind.
3. **Two template namespaces.**
   - `{{ entity.<field> }}` takes one of `name`, `namespace`, `kind`, `ref`, `title`, `owner`, `system`, `lifecycle`, `type`. Any other field is a lint error. `owner` and `system` are normalised refs.
   - `{{ annotations.<key> }}` takes the full annotation key. Only the first dot separates the namespace, so the key may contain `.` and `/` (`gitlab.com/project-id`).
   - Existing namespaces keep their current key rule.
4. **Where they may appear.**
   - Allowed: an http url's path and query (scheme and host are already literal-only), http headers, command args, and a file source's `glob`.
   - Not allowed: a file `path` (still literal; lint error as today), `permissions.hosts`, and dashboard placement inputs (lint error there).
   - Only `entity.*` and `annotations.*` may be used in a `glob`.
5. **Lint warning `entity-template-on-dashboard`** when a dashboard places a widget, directly or through a container, that uses either namespace.
6. **Runtime.** The engine's template values gain an optional entity context, built from the catalog index for a ref.
   - Without a context, a reference to either namespace fails with "only available on entity pages". This is what a dashboard placement gets.
   - With one:
     - A missing annotation, or an empty field, is `MissingValue`.
     - **URL:** percent-encoded with `encode_component`; `.`/`..` are refused (existing rule).
     - **Command arg:** passed as is, with no shell. A catalog value that would make the arg start with `-` is refused, so an annotation can't inject a flag.
     - **Glob:** glob metacharacters (`* ? [ ] { } \`) are escaped. A value containing `/`, or equal to `.`/`..`, is refused.
   - A new engine method, `run_widget_for_entity(widget, entity_ref)`, runs one widget with that context under the same approval checks and limits as a placement. It's the building block T-036b's `run_entity_section` wraps. It is **not** exposed over IPC in this task.
7. **Tests, as the constraints require.** The values `../x`, `a?b=c` and `%2F` stay inside one path segment or query value. In an http host the namespaces are a lint error. A templated executable is still refused. `{{ entity.name }}` = `../../etc/passwd` in a glob is refused and reads nothing outside the approved directory. A leading `-` in an arg is refused.

## Non-goals
- Storing pages in the snapshot and the sync plan.
- `entity_sections` / `run_entity_section` IPC, the scheduler and any UI (T-036b).
- Preferences, presets in use, approval on enable (T-037a/b).
- Example pages (T-038).

## Approaches (file sources)
- **A. Template the glob only (chosen).** The approved permission stays the literal directory, so the consent model and capability hashing don't change. The existing confinement and symlink checks still bound what is read.
- **B. Template the path after a literal prefix.** This would make the prefix the permission and add a prefix check at runtime. It's more flexible, but it changes how file permissions are derived and enforced. Rejected.

T-038's `entity-docs` becomes `path: docs/components/` with `glob: "{{ entity.name }}.md"`.

## Decided with the user
- Split T-036 into T-036a and T-036b.
- File sources use approach A.

## Calls made in this doc (correct me)
- A catalog value may not start a command arg with `-`.
- `entity.owner` and `entity.system` are full refs (`group:default/payments-team`), not bare names.
- The `pharos lint` summary names entity pages only when the repo has some, so existing CLI snapshots don't churn.
- These are recorded as decision D-051.

## Left to the builder
- How the engine's `Values` carries the entity context.
- How the run path is shared between placements and `run_widget_for_entity`.
