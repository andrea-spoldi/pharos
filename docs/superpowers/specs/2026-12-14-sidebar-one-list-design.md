# Sidebar: one dashboard list, Home first (design)

Date: 2026-12-14 · Status: proposed · Size: small change

## Why
The sidebar's grouping follows who made a dashboard, not how people use it:

- a *Platform* group and a *Mine* group;
- "Mine" reads badly;
- Home sits below Catalog.

The sample repo also shows "Teams" twice: Catalog › Teams and a Platform › Teams dashboard.
The user wants one dashboard list, with their own dashboards marked, and Home always on top.

## Goals
- **Home pinned first:** the platform's `home` dashboard is the first item in the sidebar,
  above every group. It is always the platform's `home`, never a user dashboard.
- **The landing star is unchanged:** it still marks the dashboard the app opens on, whichever it is.
- **One "Dashboards" group:** it holds the other platform dashboards in engine order, then
  the user's own, then **+ New dashboard**. The "Platform" and "Mine" headings go.
- **Yours marked by tile (approach B):** the user's dashboards carry an outlined tile, with a
  Signal Blue border and letter on Open White. Platform tiles keep the grey Mist tile.
  - It reads the same open and in the rail.
  - The item's accessible name gains "(your dashboard)".
  - The rail tooltip says "<title> · your dashboard".
- **Order:** Home, then Dashboards, then Catalog, then the footer (unchanged).
- **Narrow top bar:** its dashboard menu follows the same order and marks.
- **Sample repo:** `examples/platform-repo/dashboards/teams.yaml` is removed, since
  Catalog › Teams covers it. Demos, docs and tests that name it are updated.

## Non-goals
- No change to the engine's dashboard order, to the landing logic or to routes.
- No change to the rail Catalog flyout (D-062).
- No icon set. Home gets one drawn house glyph, in the same 14px stroke style as the
  Catalog glyph.

## Anti-goals
- Personal dashboards must not look *more* important than the platform's. The mark is quiet,
  never a filled accent block, which would clash with the current item's Accent Wash.

## Approaches considered
- **A. A glyph after the name.** Explicit when the sidebar is open, but the rail would need a
  second mark.
- **B. A different tile (chosen).** One treatment for both open and rail, carried by tone,
  which fits the Tone First rule.
- **C. Yours last after a hairline, no mark.** The quietest, but invisible in the rail.

## Decided details
- **No `home` dashboard:** when the platform has none, nothing is pinned and the list starts
  at Dashboards.
- **Home's tile:** a drawn house glyph, not a letter, so it never collides with a monogram.
  Current, hover and focus states are the same as for other items.
- **Outlined tile:** `--surface` fill, `--accent` border and letter. On the current row
  (Accent Wash) it still separates, because its fill is Open White.
- **Teams duplication in general:** a `pharos lint` warning for a dashboard titled like a
  catalog kind goes to the backlog as its own task, not this change.

## Left to the builder
- CSS class names and the exact markup of the pinned item.
- Test names.
- DESIGN.md wording, which must replace the Platform/Mine description and add the Home and
  outlined-tile rules.
