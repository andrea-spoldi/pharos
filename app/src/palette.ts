/**
 * Command palette (T-012): ranking and recent entity pages. Frontend-only; the palette searches
 * the entity and dashboard lists Home already loads. See
 * docs/superpowers/specs/2026-12-11-command-palette-design.md.
 */

export type ActionId =
  | "sync"
  | "refresh"
  | "new-dashboard"
  | "settings"
  | "toggle-sidebar"
  | "theme-light"
  | "theme-dark"
  | "theme-system";

export type PaletteItem =
  | { type: "entity"; ref: string; kind: string; name: string; title: string | null; mine: boolean }
  | { type: "dashboard"; id: string; label: string }
  | { type: "action"; id: ActionId; label: string };

/** In the order the empty palette lists them. */
export const ACTION_LABELS: Record<ActionId, string> = {
  sync: "Sync now",
  refresh: "Refresh all",
  "new-dashboard": "New dashboard",
  settings: "Settings",
  "toggle-sidebar": "Toggle sidebar",
  "theme-light": "Theme: Light",
  "theme-dark": "Theme: Dark",
  "theme-system": "Theme: System",
};

const LIMIT = 50;
export const RECENT_MAX = 8;
const KIND_ORDER = ["component", "api", "system", "resource", "domain", "group", "user"];
const GROUP = { entity: 0, dashboard: 1, action: 2 } as const;
const WORD_START = /[-_./ ]/;

type Tier = 1 | 2 | 3 | 4 | 5;

/** How well `text` matches `query` (already trimmed and lowercased): 1 exact … 5 fuzzy, null none. */
export function matchTier(query: string, text: string): Tier | null {
  const t = text.toLowerCase();
  if (t === query) return 1;
  if (t.startsWith(query)) return 2;
  let at = t.indexOf(query);
  if (at >= 0) {
    for (; at >= 0; at = t.indexOf(query, at + 1)) if (at > 0 && WORD_START.test(t[at - 1])) return 3;
    return 4;
  }
  let i = 0;
  for (const c of t) if (c === query[i]) i++;
  return i === query.length ? 5 : null;
}

const label = (i: PaletteItem) => (i.type === "entity" ? i.name : i.label);

function tierOf(query: string, i: PaletteItem): Tier | null {
  const a = matchTier(query, label(i));
  const b = i.type === "entity" && i.title ? matchTier(query, i.title) : null;
  if (a === null) return b;
  return b === null ? a : (Math.min(a, b) as Tier);
}

const kindRank = (kind: string) => {
  const n = KIND_ORDER.indexOf(kind.toLowerCase());
  return n < 0 ? KIND_ORDER.length : n;
};

/**
 * The palette's rows for `query`. Empty: the recent entities (newest first, refs no longer in
 * `items` skipped) then the actions. Otherwise by match tier; within a tier entities before
 * dashboards before actions, recent first, then the user's team's, then kind, then shorter and
 * alphabetical names.
 */
export function rankPalette(query: string, items: PaletteItem[], recent: string[], limit = LIMIT): PaletteItem[] {
  const q = query.trim().toLowerCase();
  if (!q) {
    const byRef = new Map(items.flatMap((i) => (i.type === "entity" ? [[i.ref, i] as const] : [])));
    const recents = recent.flatMap((r) => byRef.get(r) ?? []).slice(0, RECENT_MAX);
    const order = Object.keys(ACTION_LABELS);
    const acts = items
      .filter((i) => i.type === "action")
      .sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
    return [...recents, ...acts].slice(0, limit);
  }
  const recentIdx = (i: PaletteItem) => {
    const n = i.type === "entity" ? recent.indexOf(i.ref) : -1;
    return n < 0 ? Infinity : n;
  };
  const scored = items.flatMap((i) => {
    const tier = tierOf(q, i);
    if (tier === null) return [];
    const key = [
      tier,
      GROUP[i.type],
      recentIdx(i),
      i.type === "entity" && i.mine ? 0 : 1,
      i.type === "entity" ? kindRank(i.kind) : 0,
      label(i).length,
    ];
    return [{ i, key }];
  });
  scored.sort((a, b) => {
    for (let n = 0; n < a.key.length; n++) if (a.key[n] !== b.key[n]) return a.key[n] - b.key[n];
    return label(a.i).localeCompare(label(b.i));
  });
  return scored.slice(0, limit).map((s) => s.i);
}

const recentKey = (sourceUrl: string) => `pharos.recentEntities:${sourceUrl}`;

/** Entity pages opened from this source, newest first (per device, never sent to the engine). */
export function loadRecent(sourceUrl: string): string[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(recentKey(sourceUrl)) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw.filter((r): r is string => typeof r === "string").slice(0, RECENT_MAX);
  } catch {
    return [];
  }
}

/** Records `ref` as the newest recent page and returns the new list. */
export function pushRecent(sourceUrl: string, ref: string): string[] {
  const next = [ref, ...loadRecent(sourceUrl).filter((r) => r !== ref)].slice(0, RECENT_MAX);
  try {
    localStorage.setItem(recentKey(sourceUrl), JSON.stringify(next));
  } catch {
    // A non-persisted visit still counts for this session's list.
  }
  return next;
}
