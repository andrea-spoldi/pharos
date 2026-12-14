# Demo: T-047 one dashboard list, Home first

The sidebar pins the platform's Home first, lists every other dashboard in one **Dashboards**
group (your own with an outlined tile) and puts Catalog after it. The sample repo no longer ships a
Teams dashboard: Catalog › Teams covers it.

## Steps

1. `npm run dev` with the sample repo (`examples/platform-repo`), and sync, approving the change.
   The sync review lists the Teams dashboard as removed.
2. The sidebar reads, top to bottom:
   - **Home**, with a house glyph in its tile;
   - **DASHBOARDS**: Cluster, then **+ New dashboard**;
   - **CATALOG**: Components, APIs and the other kinds, through Teams;
   - the footer.
   No "Platform" or "Mine" heading remains.
3. Click **+ New dashboard** and create "On-call". It appears after Cluster, with an outlined tile:
   white fill with a blue border and letter. Cluster's tile stays grey.
4. Open On-call. Its row takes the current-row wash, and its outlined tile still reads against it.
5. Choose **Set as landing** on On-call, then restart the app (`npm run dev`). The app opens on
   On-call. **Home** is still the first item, and On-call carries the ★ in its place under Dashboards.
   Clear landing again.
6. Collapse to the rail (⌘\). The tiles are the same. Hover or Tab to On-call: the tooltip reads
   "On-call · your dashboard". Home's tooltip reads "Home".
7. With VoiceOver (⌘F5), move to On-call: it is announced as "On-call (your dashboard)".
8. Narrow the window below 900px and open the top-bar menu. It lists Home, then Dashboards
   (Cluster, then On-call outlined, then New dashboard), then Catalog, Sync now and Settings.
9. Repeat steps 2–6 in dark mode (Settings → Appearance).
10. Delete On-call to clean up.
