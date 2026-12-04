import { fireEvent, render, screen } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";
import type { SyncPlan } from "../bindings";
import { SyncReview } from "./SyncReview";

const none = { added: [], removed: [], changed: [] };
const plan: SyncPlan = {
  from_commit: "a".repeat(40),
  to_commit: "b".repeat(40),
  platform_changed: false,
  widgets: { ...none, changed: ["status-page"] },
  dashboards: none,
  catalog: none,
  entity_pages: none,
  diagnostics: [],
  capabilities: {
    "status-page": { hosts: ["https://status.acme.dev"] },
    "other-widget": { hosts: ["https://old.acme.dev"] },
  },
  capability_hash: "sha256:y",
  capability_changes: {
    "status-page": { added: { hosts: ["https://status.acme.dev"] }, removed: {} },
  },
  needs_consent: true,
  skipped: [],
};

const show = (p: SyncPlan, onApply = vi.fn()) => {
  render(() => (
    <SyncReview plan={p} firstSync={false} busy={false} onApply={onApply} onDiscard={() => {}} onReview={() => {}} />
  ));
  return onApply;
};

describe("SyncReview", () => {
  it("lists only added capabilities per widget", () => {
    show(plan);
    const text = screen.getByTestId("capabilities").textContent!;
    expect(text).toContain("New permissions");
    expect(text).toContain("status-page");
    expect(text).toContain("https://status.acme.dev");
    expect(document.body.textContent).not.toContain("old.acme.dev");
    expect(document.body.textContent).not.toContain("other-widget");
  });

  it("shows removals under No longer needed", () => {
    show({
      ...plan,
      capability_changes: {
        ...plan.capability_changes,
        legacy: { added: {}, removed: { executables: ["kubectl"] } },
      },
    });
    const removed = screen.getByTestId("capabilities-removed");
    expect(removed.textContent).toContain("No longer needed");
    expect(removed.textContent).toContain("legacy");
    expect(removed.textContent).toContain("kubectl");
  });

  it("shows catalog changes on their own line", () => {
    show({ ...plan, catalog: { ...none, added: ["component:default/audit"] } });
    const line = screen.getByText("Catalog:").closest("li")!;
    expect(line.textContent).toContain("added component:default/audit");
  });

  it("lists entity page changes on their own line", () => {
    show({ ...plan, entity_pages: { ...none, added: ["component"] } });
    const line = screen.getByText("Entity pages:").closest("li")!;
    expect(line.textContent).toContain("added component");
  });

  it("shortens a long change list to the first ten and a count", () => {
    const refs = Array.from({ length: 25 }, (_, i) => `component:default/c${String(i).padStart(2, "0")}`);
    show({ ...plan, catalog: { ...none, added: refs } });
    const text = screen.getByText("Catalog:").closest("li")!.textContent!;
    expect(text).toContain("component:default/c09");
    expect(text).not.toContain("component:default/c10");
    expect(text).toContain("and 15 more");
  });

  it("Apply, keep these blocked calls onApply(false)", () => {
    const onApply = show(plan);
    fireEvent.click(screen.getByText("Apply, keep these blocked"));
    expect(onApply).toHaveBeenCalledWith(false);
  });

  it("Approve and apply calls onApply(true)", () => {
    const onApply = show(plan);
    fireEvent.click(screen.getByText("Approve and apply"));
    expect(onApply).toHaveBeenCalledWith(true);
  });

  it("offers a plain Apply when nothing needs consent", () => {
    const onApply = show({ ...plan, capability_changes: {}, needs_consent: false });
    expect(screen.queryByTestId("capabilities")).toBeNull();
    expect(screen.queryByText("Approve and apply")).toBeNull();
    fireEvent.click(screen.getByText("Apply"));
    expect(onApply).toHaveBeenCalledWith(false);
  });

  it("names widgets skipped because only off sections use them", () => {
    show({ ...plan, capability_changes: {}, needs_consent: false, skipped: ["sec-http", "sec-b"] });
    const line = screen.getByTestId("skipped").textContent!;
    expect(line).toContain(
      "2 widgets used only by entity sections you haven't turned on: you'll be asked when you turn one on.",
    );
    expect(line).toContain("sec-http, sec-b");
    expect(screen.getByText("Apply")).toBeTruthy();
    expect(screen.queryByText("Approve and apply")).toBeNull();
  });

  it("uses the singular for one skipped widget", () => {
    show({ ...plan, skipped: ["sec-http"] });
    expect(screen.getByTestId("skipped").textContent).toContain("1 widget used only by entity sections");
  });

  it("says nothing about skipped widgets when there are none", () => {
    show(plan);
    expect(screen.queryByTestId("skipped")).toBeNull();
  });
});
