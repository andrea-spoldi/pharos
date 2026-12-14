# Demo: T-045 catalog explorer states

The catalog explorer says when it is loading, names its count, sorts by column and explains an
empty kind. The entity breadcrumb's "Catalog" is no longer a link to Components.

## Steps

1. `npm run dev` with a synced platform repo.
2. Open **Catalog → Components**. Under the title the count reads like "3 components". On a slow
   machine "Loading components…" shows first.
3. Pick an owner filter: the count reads "1 of 3 components" (or similar). Clear filters.
4. Open **APIs** with a single API in the repo: the count reads "1 API".
5. Back in Components, the Name header shows ↑ and rows are A→Z by name. Click **Owner**: rows
   group by owner A→Z, ↑ moves to Owner. Click **Owner** again: ↓, Z→A; rows with no owner stay
   last. Tab to a header and press Enter/Space: it sorts the same way.
6. Open **Systems** and keep it open. In the platform repo, delete every `kind: System` entity,
   commit, then click **Sync now** and apply. Systems stays open with a notice:
   "There are no systems in the catalog of the last applied sync." No table shows. (Restore the
   systems and sync again afterwards.)
7. Open any entity: the breadcrumb reads "Catalog › Components", where only "Components" is a link.
8. Switch to dark mode (Settings → Appearance): the sorted header is readable and the arrow
   shows.
