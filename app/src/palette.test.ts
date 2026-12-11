import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ACTION_LABELS, type ActionId, loadRecent, matchTier, type PaletteItem, pushRecent, rankPalette } from "./palette";

const ent = (ref: string, opts: { title?: string; mine?: boolean } = {}): PaletteItem => {
  const kind = ref.slice(0, ref.indexOf(":"));
  return { type: "entity", ref, kind, name: ref.slice(ref.lastIndexOf("/") + 1), title: opts.title ?? null, mine: !!opts.mine };
};
const actions: PaletteItem[] = (Object.keys(ACTION_LABELS) as ActionId[]).map((id) => ({
  type: "action",
  id,
  label: ACTION_LABELS[id],
}));
const items: PaletteItem[] = [
  ent("group:default/team-payments"),
  ent("system:default/payments"),
  ent("api:default/payments-api"),
  ent("component:default/payment-gateway"),
  ent("component:billing/payments"),
  ent("component:default/payout-worker"),
  ent("component:default/payment-service", { mine: true }),
  { type: "dashboard", id: "payments-overview", label: "Payments overview" },
  ...actions,
];
const key = (i: PaletteItem) => (i.type === "entity" ? i.ref : i.type === "dashboard" ? `dashboard:${i.id}` : `action:${i.id}`);

describe("matchTier", () => {
  it("grades exact, prefix, word-prefix, substring and fuzzy matches", () => {
    expect(matchTier("pay", "pay")).toBe(1);
    expect(matchTier("pay", "payment-service")).toBe(2);
    expect(matchTier("serv", "payment-service")).toBe(3);
    expect(matchTier("ment", "payment-service")).toBe(4);
    expect(matchTier("pmtsvc", "payment-service")).toBe(5);
    expect(matchTier("xyz", "payment-service")).toBeNull();
  });

  it("ignores case in the text", () => {
    expect(matchTier("pay", "Payments overview")).toBe(2);
  });
});

describe("rankPalette", () => {
  it("puts a better match tier before any boost", () => {
    const out = rankPalette("payments", items, []).map(key);
    expect(out.slice(0, 2).sort()).toEqual(["component:billing/payments", "system:default/payments"]);
    expect(out.indexOf("api:default/payments-api")).toBeGreaterThan(1);
  });

  it("orders a tier by recent, yours, kind, then dashboards", () => {
    const out = rankPalette("pay", items, ["component:default/payout-worker"]).map(key);
    expect(out).toEqual([
      "component:default/payout-worker",
      "component:default/payment-service",
      "component:billing/payments",
      "component:default/payment-gateway",
      "api:default/payments-api",
      "system:default/payments",
      "dashboard:payments-overview",
      "group:default/team-payments",
    ]);
  });

  it("matches the title as well as the name", () => {
    const ledger = ent("component:default/svc-17", { title: "Ledger" });
    expect(rankPalette("led", [ledger, ...items], []).map(key)[0]).toBe("component:default/svc-17");
  });

  it("trims and lowercases the query", () => {
    expect(rankPalette("  Pay ", items, [])).toEqual(rankPalette("pay", items, []));
  });

  it("shows recent entities newest first, then actions, for an empty query", () => {
    const out = rankPalette("", items, [
      "component:default/payment-gateway",
      "component:default/gone",
      "system:default/payments",
    ]).map(key);
    expect(out).toEqual([
      "component:default/payment-gateway",
      "system:default/payments",
      ...(Object.keys(ACTION_LABELS) as ActionId[]).map((id) => `action:${id}`),
    ]);
  });

  it("keeps at most 8 recents for an empty query", () => {
    const many = Array.from({ length: 10 }, (_, n) => ent(`component:default/svc-${n}`));
    const out = rankPalette("", many, many.map(key));
    expect(out).toHaveLength(8);
  });

  it("caps the list at 50", () => {
    const many = Array.from({ length: 60 }, (_, n) => ent(`component:default/svc-${n}`));
    expect(rankPalette("svc", many, [])).toHaveLength(50);
  });

  it("finds actions by label, only those the caller passed", () => {
    expect(rankPalette("them", items, []).map(key)).toEqual(["action:theme-dark", "action:theme-light", "action:theme-system"]);
    const noSync = items.filter((i) => !(i.type === "action" && i.id === "sync"));
    expect(rankPalette("sync", noSync, [])).toEqual([]);
  });
});

describe("recent entity pages", () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => vi.restoreAllMocks());

  it("moves a revisited ref to the front without duplicating it", () => {
    pushRecent("/repo", "a");
    pushRecent("/repo", "b");
    expect(pushRecent("/repo", "a")).toEqual(["a", "b"]);
    expect(loadRecent("/repo")).toEqual(["a", "b"]);
    expect(localStorage.getItem("pharos.recentEntities:/repo")).toBe('["a","b"]');
  });

  it("keeps the 8 newest", () => {
    for (let n = 0; n < 10; n++) pushRecent("/repo", `r${n}`);
    expect(loadRecent("/repo")).toEqual(["r9", "r8", "r7", "r6", "r5", "r4", "r3", "r2"]);
  });

  it("keeps one list per source URL", () => {
    pushRecent("/one", "a");
    pushRecent("/two", "b");
    expect(loadRecent("/one")).toEqual(["a"]);
    expect(loadRecent("/two")).toEqual(["b"]);
  });

  it("reads malformed storage as empty, dropping non-strings", () => {
    localStorage.setItem("pharos.recentEntities:/repo", "{nope");
    expect(loadRecent("/repo")).toEqual([]);
    localStorage.setItem("pharos.recentEntities:/repo", '{"a":1}');
    expect(loadRecent("/repo")).toEqual([]);
    localStorage.setItem("pharos.recentEntities:/repo", '["a",3,null,"b"]');
    expect(loadRecent("/repo")).toEqual(["a", "b"]);
  });

  it("survives unavailable storage", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(loadRecent("/repo")).toEqual([]);
    expect(pushRecent("/repo", "a")).toEqual(["a"]);
  });
});
