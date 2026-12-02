# T-033b: Catalog index and read-only IPC (design)

Date: 2026-12-02. Task: T-033b (slice 15). Builds on T-033a (D-047), T-033c (D-048).
Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (sections "Index" and "IPC").

## Intent
T-034's explorer and entity pages need a stored, queryable catalog. The catalog must match the last **applied** sync, the same way widgets and dashboards do, never the clone on disk, which may sit at an unreviewed commit. The frontend only names entities. It reads entity data and never executes anything.

## Findings that shaped it
- Catalog lint already reaches the sync review. `plan_sync` runs the full `pharos_manifest::lint`, which includes catalog lint since T-033a, and lint errors block `apply_sync` (`LintErrors`). Nothing is needed here.
- A sync that changes only catalog files is reported as "nothing changed". `SyncPlan` lists only widget and dashboard changes, and `Home.tsx` `isUpToDate` mirrors that.
- `db::store_snapshot` already writes the snapshot in one transaction.

## Goals
1. **Migration 007:** two tables, both `ON DELETE CASCADE` from `sources`.
   - `catalog_entities`: (source_id, ref) PK, kind, namespace, name, title, description, owner_ref, system_ref, lifecycle, type, tags JSON, annotations JSON, links JSON, document JSON, file.
   - `catalog_relations`: source_id, source_ref, type, target_ref.

   Both are rebuilt in full inside `store_snapshot`.
2. **`SyncPlan.catalog: Changes`** lists entity refs added, changed or removed against the stored index. The review shows a **Catalog** line, and `is_up_to_date` and its frontend mirror include it.
3. **Read-only engine API and IPC:**
   - `list_entities(filter)`: filters by kind, owner, lifecycle, type and tag, plus a `query` substring search over name, title, description and tags. All matches are case-insensitive. Results are summaries sorted by ref.
   - `get_entity(ref)`: the entity with its annotations, links, file and document. Each relation carries the target's kind, title and `resolved`.
   - An unknown ref is an error. An empty list is returned before the first sync. `get_entity` takes `kind:name` or `kind:namespace/name`.
4. **Names follow Backstage's rule:**
   - `[A-Za-z0-9]` runs joined by single `-`, `_` or `.`, at most 63 characters. That rules out `.`, `..`, slashes, and leading or trailing separators.
   - It applies to entity names and namespaces, and to every part of a reference.
   - A bad `metadata.name` or `metadata.namespace` is the lint error `catalog-invalid-name`. A bad reference stays `catalog-invalid-ref`.
5. **`pharos catalog show <PATH> <REF>`** also takes a bare name.
   - One entity with that name: it is shown.
   - None: exit 1, "no entity named".
   - Several: exit 2, with an error listing their refs.

## Non-goals
- Frontend catalog pages (T-034) and entity sections (T-036).
- Incremental index updates.
- Bare names over IPC.

## Approaches
There is one sensible way: store the index with the snapshot. Two alternatives were set aside:
- **Read the catalog from the clone on each IPC call.** It would show an unreviewed commit while a sync awaits review, which breaks the snapshot rule.
- **Store one JSON blob per source.** It rules out filtering by kind and owner in SQL, and the parent spec names tables.

## Left to the builder
- Whether filters run in SQL or after loading.
- The exact struct names, as long as the plan's interfaces hold.
- The README wording and the demo script `docs/demos/slice-15-catalog-index.md`.
