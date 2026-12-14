import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type EntityFilter, type EntitySummary } from "../bindings";
import { CatalogExplorer } from "./CatalogExplorer";

vi.mock("../bindings", () => ({ commands: { listEntities: vi.fn() } }));

const ok = <T,>(data: T) => ({ status: "ok" as const, data });

const entity = (name: string, owner: string, more: Partial<EntitySummary> = {}): EntitySummary => ({
  ref: `component:default/${name}`,
  kind: "component",
  namespace: "default",
  name,
  title: null,
  description: null,
  owner,
  system: null,
  lifecycle: "production",
  type: "service",
  tags: [],
  ...more,
});

const all = [
  entity("ledger", "group:default/payments-team", { title: "Ledger", lifecycle: "experimental" }),
  entity("notification-service", "group:default/platform-team", { description: "Email and push" }),
  entity("payment-service", "group:default/payments-team", { tags: ["java"] }),
];

/** Mimics the engine's owner filter; any other filter matches nothing unless it is empty. */
function respond(filter: EntityFilter) {
  if (filter.query === "zzz") return ok([]);
  return ok(all.filter((e) => !filter.owner || e.owner === filter.owner));
}

describe("CatalogExplorer", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.mocked(commands.listEntities).mockReset();
    vi.mocked(commands.listEntities).mockImplementation(async (f) => respond(f));
  });

  it("a load error explains the fix: a sentence, Sync now and collapsed details", async () => {
    vi.mocked(commands.listEntities).mockResolvedValue({ status: "error", error: { kind: "internal", message: "db locked" } } as never);
    const onSync = vi.fn();
    render(() => <CatalogExplorer kind="component" recovery={{ onSync, onSettings: () => {} }} />);
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("strong")!.textContent).toBe("Could not read the catalog.");
    expect(alert.querySelector("details")!.open).toBe(false);
    fireEvent.click(within(alert).getByRole("button", { name: "Sync now" }));
    expect(onSync).toHaveBeenCalled();
  });

  it("says it is loading until the first list arrives", async () => {
    const pending: ((v: unknown) => void)[] = [];
    vi.mocked(commands.listEntities).mockImplementation(() => new Promise((r) => pending.push(r)) as never);
    render(() => <CatalogExplorer kind="component" />);
    expect((await screen.findByRole("status")).textContent).toBe("Loading components…");
    pending.forEach((r) => r(ok(all)));
    await waitFor(() => expect(screen.queryByText("Loading components…")).toBeNull());
  });

  it("labels a count of one in the singular", async () => {
    vi.mocked(commands.listEntities).mockResolvedValue(ok([all[0]]));
    render(() => <CatalogExplorer kind="api" />);
    expect(await screen.findByText("1 API")).toBeTruthy();
  });

  it("says when a kind has nothing after a sync", async () => {
    vi.mocked(commands.listEntities).mockResolvedValue(ok([]));
    render(() => <CatalogExplorer kind="system" />);
    expect(await screen.findByText("There are no systems in the catalog of the last applied sync.")).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("sorts by a column, and reverses on a second click", async () => {
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "Ledger" });
    const names = () => Array.from(document.querySelectorAll("tbody tr td:first-child")).map((td) => td.textContent);
    const owner = screen.getByRole("button", { name: "Owner" });
    expect(screen.getByRole("columnheader", { name: "Name" }).getAttribute("aria-sort")).toBe("ascending");
    fireEvent.click(owner);
    expect(owner.closest("th")!.getAttribute("aria-sort")).toBe("ascending");
    expect(screen.getByRole("columnheader", { name: "Name" }).getAttribute("aria-sort")).toBeNull();
    expect(names()).toEqual(["Ledger", "payment-service", "notification-service"]);
    fireEvent.click(owner);
    expect(owner.closest("th")!.getAttribute("aria-sort")).toBe("descending");
    expect(names()).toEqual(["notification-service", "Ledger", "payment-service"]);
    fireEvent.click(screen.getByRole("button", { name: "Name" }));
    expect(names()).toEqual(["Ledger", "notification-service", "payment-service"]);
  });

  it("lists entities with links to their pages and owners", async () => {
    render(() => <CatalogExplorer kind="component" />);
    expect(await screen.findByRole("heading", { name: "Components" })).toBeTruthy();
    const link = await screen.findByRole("link", { name: "Ledger" });
    expect(link.getAttribute("href")).toBe("#/e/component/default/ledger");
    const row = link.closest("tr")!;
    expect(within(row).getByRole("link", { name: "payments-team" }).getAttribute("href")).toBe(
      "#/e/group/default/payments-team",
    );
    expect(row.textContent).toContain("experimental");
    expect(screen.getByText("3 components")).toBeTruthy();
  });

  it("filters by owner, shows the count and saves the filter", async () => {
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "Ledger" });
    fireEvent.change(screen.getByLabelText("Owner"), { target: { value: "group:default/payments-team" } });
    await waitFor(() =>
      expect(commands.listEntities).toHaveBeenLastCalledWith({ kind: "component", owner: "group:default/payments-team" }),
    );
    expect(await screen.findByText("2 of 3 components")).toBeTruthy();
    expect(screen.queryByRole("link", { name: "notification-service" })).toBeNull();
    expect(JSON.parse(localStorage.getItem("pharos.catalog.filter.component")!)).toEqual({
      owner: "group:default/payments-team",
    });
  });

  it("restores the saved filter", async () => {
    localStorage.setItem("pharos.catalog.filter.component", JSON.stringify({ owner: "group:default/platform-team" }));
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "notification-service" });
    expect((screen.getByLabelText("Owner") as HTMLSelectElement).value).toBe("group:default/platform-team");
    expect(commands.listEntities).toHaveBeenCalledWith({ kind: "component", owner: "group:default/platform-team" });
  });

  it("sends the search text as query", async () => {
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "Ledger" });
    fireEvent.input(screen.getByLabelText("Search"), { target: { value: "push" } });
    await waitFor(() => expect(commands.listEntities).toHaveBeenLastCalledWith({ kind: "component", query: "push" }));
  });

  it("offers Clear filters when nothing matches", async () => {
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "Ledger" });
    fireEvent.input(screen.getByLabelText("Search"), { target: { value: "zzz" } });
    expect(await screen.findByText("No components match these filters.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(() => expect(commands.listEntities).toHaveBeenLastCalledWith({ kind: "component" }));
    expect(await screen.findByRole("link", { name: "Ledger" })).toBeTruthy();
    expect((screen.getByLabelText("Search") as HTMLInputElement).value).toBe("");
  });

  it("reloads after a sync", async () => {
    const [version, setVersion] = createSignal(0);
    render(() => <CatalogExplorer kind="component" version={version()} />);
    await screen.findByRole("link", { name: "Ledger" });
    vi.mocked(commands.listEntities).mockImplementation(async () => ok(all.slice(1)));
    setVersion(1);
    await waitFor(() => expect(screen.queryByRole("link", { name: "Ledger" })).toBeNull());
    expect(screen.getByText("2 components")).toBeTruthy();
  });

  it("offers Clear filters while a saved filter matches no option", async () => {
    localStorage.setItem("pharos.catalog.filter.component", JSON.stringify({ tag: "gone" }));
    vi.mocked(commands.listEntities).mockImplementation(async () => ok(all));
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "Ledger" });
    fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(() => expect(commands.listEntities).toHaveBeenLastCalledWith({ kind: "component" }));
    expect(screen.queryByRole("button", { name: "Clear filters" })).toBeNull();
  });

  it("offers each filter's distinct values with Any first", async () => {
    render(() => <CatalogExplorer kind="component" />);
    await screen.findByRole("link", { name: "Ledger" });
    const options = (label: string) =>
      Array.from((screen.getByLabelText(label) as HTMLSelectElement).options).map((o) => o.textContent);
    expect(options("Owner")).toEqual(["Any", "payments-team", "platform-team"]);
    expect(options("Lifecycle")).toEqual(["Any", "experimental", "production"]);
    expect(options("Type")).toEqual(["Any", "service"]);
    expect(options("Tag")).toEqual(["Any", "java"]);
  });
});
