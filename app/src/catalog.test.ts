import { beforeEach, describe, expect, it, vi } from "vitest";
import type { EntitySummary } from "./bindings";
import { entityPath, kindLabel, kindsPresent, loadFilter, refFromParams, refKind, saveFilter } from "./catalog";

const summary = (ref: string): EntitySummary => {
  const [kind, rest] = ref.split(":");
  const [namespace, name] = rest.split("/");
  return {
    ref,
    kind,
    namespace,
    name,
    title: null,
    description: null,
    owner: null,
    system: null,
    lifecycle: null,
    type: null,
    tags: [],
  };
};

/** Splits `/e/<kind>/<ns>/<name>` the way the router does, still encoded. */
const params = (path: string) => {
  const [, e, kind, namespace, name] = path.split("/");
  expect(e).toBe("e");
  return [kind, namespace, name] as const;
};

describe("catalog helpers", () => {
  beforeEach(() => localStorage.clear());

  it("lists kinds present in sidebar order, without users", () => {
    const list = ["group:default/a", "user:default/u", "component:default/x", "component:default/y", "api:default/p"].map(
      summary,
    );
    expect(kindsPresent(list)).toEqual([
      { kind: "component", label: "Components", mono: "C", count: 2 },
      { kind: "api", label: "APIs", mono: "A", count: 1 },
      { kind: "group", label: "Teams", mono: "T", count: 1 },
    ]);
  });

  it("labels kinds", () => {
    expect(kindLabel("resource")).toBe("Resources");
    expect(kindLabel("user")).toBe("Users");
    expect(kindLabel("widget")).toBe("widget");
    expect(refKind("api:default/payments-api")).toBe("api");
  });

  it("round-trips odd names through entity paths", () => {
    for (const ref of ["component:ops/a.b_c", "component:default/a b", "group:default/payments-team"]) {
      expect(refFromParams(...params(entityPath(ref)))).toBe(ref);
    }
    expect(entityPath("component:default/a b")).toBe("/e/component/default/a%20b");
  });

  it("keeps a malformed segment as text", () => {
    expect(refFromParams("component", "default", "%E0%A4%A")).toBe("component:default/%E0%A4%A");
  });

  it("falls back to no filter when storage throws or holds junk", () => {
    for (const junk of ["{", "[1]", '{"owner":5}', "null"]) {
      localStorage.setItem("pharos.catalog.filter.component", junk);
      expect(loadFilter("component")).toEqual({});
    }
    const spy = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(loadFilter("component")).toEqual({});
    spy.mockRestore();
  });

  it("saves filters per kind, never the kind", () => {
    saveFilter("component", { kind: "api", owner: "group:default/x", tag: "java", query: "pay" });
    expect(loadFilter("component")).toEqual({ owner: "group:default/x", tag: "java", query: "pay" });
    expect(loadFilter("api")).toEqual({});
  });
});
