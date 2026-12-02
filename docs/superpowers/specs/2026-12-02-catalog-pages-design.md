# T-034: Catalog explorer, entity and group pages (design)

Date: 2026-12-02. Task: T-034 (slice 15). Builds on T-033b (D-049).
Parent spec: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md` (T-033 "Catalog explorer, entity and group pages").
Mockup: https://claude.ai/artifact/S8EEqHfyULE8poyz7E6sfK. T-034 takes the sidebar Catalog group and the baseline from it: header, About, Ownership & relations.

## Intent
Let people browse the catalog the app now stores, from the sidebar:
- an explorer per kind;
- a page per entity that answers "what is this, who owns it, how does it connect";
- a group page with its members and what the group owns.

It reads only `list_entities` and `get_entity` (D-049). Customize, sections and "my team" are T-036 and T-037.

## Decided with the user
- **Entity links are clickable and opened by Rust (option B).** It partly reverses D-026: markdown links stay text.
  - A new command `open_entity_link(entity_ref, index)` takes only the entity ref and the link's position.
  - The engine reads the URL from the stored index and allows only `http`/`https`. Rust opens it, as `report_widget` already does.
  - The frontend never sends a URL.
  - The alternative (links as text plus URL) was rejected: repo and runbook links you cannot click make the page feel broken.

## Goals
1. **Sidebar Catalog group** above Platform, in the sidebar and the narrow bar.
   - One item per kind present in the index, in this order: Components, APIs, Systems, Domains, Resources, Teams (Group).
   - Users get no item; they are reached from group pages.
   - The list comes from `list_entities({})` and refreshes after each sync.
2. **Routes** `/catalog/:kind` and `/e/:kind/:namespace/:name` (each segment URI-encoded), rendered inside Home.
   - An unknown or malformed entity shows "Not in the catalog" with a link back to its explorer.
3. **Explorer:**
   - Header: the kind and the count.
   - Filter bar: search, plus Owner, Lifecycle, Type and Tag selects. Their options come from that kind's entities.
   - Filters are kept per kind in `localStorage`, with the `theme.ts` try/catch pattern.
   - Table: Name (link), Owner (link), Type, Lifecycle, Description, sorted by name.
   - Filtering goes through `list_entities`, so the engine's semantics are the only ones.
4. **Entity page:**
   - Breadcrumb `Catalog › <Kind plural>`.
   - **Header:**
     - the title (or name);
     - chips: kind · type, and lifecycle (`production` gets the `--ok` dot);
     - a meta line: Owner and System as links, then each `metadata.links` entry (title, else URL) as a button that calls `open_entity_link`.
   - **About:** description, owner, system, domain, lifecycle, type, tags.
   - **Ownership & relations:**
     - **Owner card:** the owning group's display name (`spec.profile.displayName`, else title, else name), plus `slack.com/channel` and `pharos.io/oncall` when present.
     - **Relation lists:** Depends on, Provides, Consumes, Used by (dependencyOf + apiConsumedBy), Provided by, Part of, Has part, Member of.
     - Each target links to its page; unresolved targets are muted with "not in catalog".
   - **Layout:** About 7 of 12 columns, Ownership & relations 5, one column below 900px.
5. **Group page:** the same header and breadcrumb (Teams).
   - About: display name, email, parent, children.
   - **Members:** users with `hasMember`, showing each user's display name and linking to the user.
   - **Owns:** `ownerOf` targets grouped by kind.
6. **Styling:** existing tokens only, following the mockup.
   - Chips: 999px radius and `--border`; the kind chip uses `--accent-wash` / `--accent-weak`.
   - New pieces go into the design system (`app/DESIGN.md`, `app/.impeccable/design.json`) through impeccable.

## Non-goals
- Customize, sections, presets, "my team" and the "your team" chip (T-036, T-037).
- Star, tier, a dependency graph.
- Clickable markdown links.

## Constraints
- **Nothing executable crosses IPC:** `open_entity_link` takes a ref and an index; the URL comes from the stored index.
- **Schemes:** only `http://` and `https://` (any case) open. `javascript:`, `file:`, `data:`, relative URLs and anything else give an error.
- **Frontend capabilities:** they still grant no opener (`frontend_capabilities_cannot_open_urls` stays green).
- Bindings are regenerated, never hand-edited.

## Approaches
There is one sensible way: frontend screens inside the existing Home shell over the T-033b IPC, plus one Rust command for links. Two alternatives were set aside:
- **A separate top-level router outside Home.** It would lose the sidebar and sync status.
- **Client-side filtering of a full list.** It would duplicate the engine's filter semantics.

## Left to the builder
- Component boundaries and file names within `app/src/screens` and `app/src/components`.
- Exact CSS class names.
- README wording and the demo script `docs/demos/slice-15-catalog-pages.md`.
