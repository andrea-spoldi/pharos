# Demo — T-043: one Catalog entry in the rail

From the T-039 UI review (D-062): in the rail, catalog kinds and dashboards used the same letter
tiles ("Components" and a "C…" dashboard looked alike). The rail now shows one Catalog item with a
drawn glyph; its kinds open beside it.

## Setup
`npm run dev` with `examples/platform-repo` connected and synced. Window wider than 900px.

## Steps
1. Press ⌘\ until the sidebar is the 56px rail.
   - Under the brand there is one Catalog item (a small list glyph), then the dashboard monograms.
   - Hover it: the tooltip says "Catalog".
2. Click Catalog: the kinds (Components, APIs, Systems, Domains, Resources, Teams — those present)
   open in a small menu to the right of the item; no tooltip stays on top of it.
3. Click **Teams**: the Teams explorer opens, the menu closes, and the Catalog item is current
   (blue bar + wash). Open the menu again: Teams is in bold.
4. Open the menu, press Escape: it closes and focus is on the Catalog item. Open it, click on the page:
   it closes. Open it, press Tab past the last kind: it closes.
5. Open it and press ⌘\: the sidebar opens with the full Catalog group (one row per kind) and no menu.
6. Repeat 1–3 in dark mode (Settings → Appearance → Dark).

## Expected
- In the rail nothing in the Catalog looks like a dashboard monogram.
- The open sidebar and the narrow top bar are unchanged.
