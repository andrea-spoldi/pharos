import { createMemoryHistory, MemoryRouter, Route } from "@solidjs/router";
import { render as renderUi, screen, waitFor } from "@solidjs/testing-library";
import { createSignal, type JSX } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type EntitySectionView, type EntitySections as Sections, type PlacementView } from "../bindings";
import { EntitySections } from "./EntitySections";
import { createEntitySections } from "../entitySections";

/** The page-level wiring: one shared load, handed to the cards. */
function Loaded(props: { entityRef: string; version?: number }) {
  const data = createEntitySections(
    () => props.entityRef,
    () => props.version,
  );
  return <EntitySections data={data} version={props.version} />;
}

vi.mock("../bindings", () => ({
  commands: { entitySections: vi.fn(), runEntitySection: vi.fn(), runPlacement: vi.fn(), approveWidget: vi.fn(), reportWidget: vi.fn() },
}));

window.scrollTo = vi.fn() as typeof window.scrollTo;

const REF = "component:default/payment-service";
const ok = <T,>(data: T) => ({ status: "ok" as const, data });

const render = (ui: () => JSX.Element) => {
  const history = createMemoryHistory();
  history.set({ value: "/e" });
  return renderUi(() => (
    <MemoryRouter history={history}>
      <Route path={["/e", "/settings"]} component={ui} />
    </MemoryRouter>
  ));
};

function placement(over: Partial<PlacementView> = {}): PlacementView {
  return {
    widget: "w",
    container: false,
    title: null,
    x: 0,
    y: 0,
    w: 12,
    h: 1,
    manifest: {
      apiVersion: "pharos.io/v1alpha1",
      kind: "Widget",
      metadata: { name: "w", title: "Widget title", version: null, description: null },
      spec: {
        source: { type: "http", url: "https://x.test", headers: {}, rows: null },
        refresh: null,
        inputs: {},
        view: { type: "raw", columns: [], content: null },
        permissions: { hosts: [] },
      },
    },
    status: { kind: "runnable" },
    inputs: {},
    typed_inputs: {},
    reads: null,
    id: null,
    children: [],
    ...over,
  } as PlacementView;
}

function section(id: string, over: Partial<EntitySectionView> = {}): EntitySectionView {
  return {
    id,
    title: id.toUpperCase(),
    group: null,
    description: null,
    width: 12,
    default_on: true,
    enabled: true,
    new: false,
    missing_annotations: [],
    missing_fields: [],
    needs: {},
    placement: placement(),
    ...over,
  } as EntitySectionView;
}

const page = (sections: EntitySectionView[]): Sections => ({ page: "component", team: null, mine: null, has_override: false, sections, presets: [] });
const headings = () => Array.from(document.querySelectorAll(".entity-sections .widget-head strong")).map((e) => e.textContent);

describe("EntitySections", () => {
  beforeEach(() => {
    vi.mocked(commands.entitySections).mockReset();
    vi.mocked(commands.runEntitySection).mockReset().mockResolvedValue(ok({ rows: [{ value: "row" }], truncated: false }));
    vi.mocked(commands.runPlacement).mockReset();
  });

  it("shows enabled, available sections in template order", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(
      ok(
        page([
          section("a"),
          section("b", { enabled: false, default_on: false }),
          section("c", { missing_annotations: ["t/x"] }),
          section("d", { missing_fields: ["system"] }),
          section("e", { placement: placement({ status: { kind: "static" } }) }),
        ]),
      ),
    );
    render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(headings()).toEqual(["A", "E"]));
    await waitFor(() => expect(commands.runEntitySection).toHaveBeenCalledWith(REF, "a"));
    expect(commands.runEntitySection).toHaveBeenCalledTimes(1);
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("uses each section's width", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(page([section("a", { width: 7, placement: placement({ w: 7 }) })])));
    render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(headings()).toEqual(["A"]));
    const article = document.querySelector(".entity-sections article") as HTMLElement;
    expect(article.style.gridColumn).toBe("span 7");
  });

  it("renders nothing without a page", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok({ page: null, team: null, mine: null, has_override: false, sections: [], presets: [] }));
    render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalled());
    expect(document.querySelector(".entity-sections")).toBeNull();
  });

  it("a load error is shown inline", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue({ status: "error", error: { kind: "internal", message: "db locked" } } as never);
    render(() => <Loaded entityRef={REF} version={1} />);
    expect((await screen.findByRole("alert")).textContent).toContain("Could not load this page's sections.");
  });

  it("reloads and re-runs after a sync", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(page([section("a")])));
    const [version, setVersion] = createSignal(1);
    render(() => <Loaded entityRef={REF} version={version()} />);
    await waitFor(() => expect(commands.runEntitySection).toHaveBeenCalledTimes(1));
    setVersion(2);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(commands.runEntitySection).toHaveBeenCalledTimes(2));
  });

  it("a failing section shows its error and others still render", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(page([section("a"), section("e2")])));
    vi.mocked(commands.runEntitySection).mockImplementation(async (_ref, id) =>
      id === "e2"
        ? ({ status: "error", error: { kind: "notRunnable", message: "section `e2` is turned off" } } as never)
        : ok({ rows: [{ value: "row" }], truncated: false }),
    );
    render(() => <Loaded entityRef={REF} version={1} />);
    expect((await screen.findByRole("alert")).textContent).toContain("Could not run this widget");
    expect(headings()).toEqual(["A", "E2"]);
  });

  it("a sync re-runs each section once and keeps its card", async () => {
    vi.mocked(commands.entitySections).mockImplementation(async () => ok(page([section("a")])));
    const [version, setVersion] = createSignal(1);
    render(() => <Loaded entityRef={REF} version={version()} />);
    await waitFor(() => expect(commands.runEntitySection).toHaveBeenCalledTimes(1));
    const card = document.querySelector(".entity-sections article");
    setVersion(2);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalledTimes(2));
    await new Promise((r) => setTimeout(r, 50));
    expect(commands.runEntitySection).toHaveBeenCalledTimes(2);
    expect(document.querySelector(".entity-sections article")).toBe(card);
  });

  it("moving to another entity runs only that entity's sections", async () => {
    const OTHER = "component:default/ledger";
    let release: () => void = () => {};
    vi.mocked(commands.entitySections).mockImplementation(async (ref) => {
      if (ref === OTHER) await new Promise<void>((r) => (release = r));
      return ok(page([section(ref === OTHER ? "b" : "a")]));
    });
    const [entity, setEntity] = createSignal(REF);
    render(() => <Loaded entityRef={entity()} version={1} />);
    await waitFor(() => expect(commands.runEntitySection).toHaveBeenCalledTimes(1));
    setEntity(OTHER);
    await new Promise((r) => setTimeout(r, 20));
    expect(headings()).toEqual([]);
    release();
    await waitFor(() => expect(headings()).toEqual(["B"]));
    await new Promise((r) => setTimeout(r, 20));
    expect(vi.mocked(commands.runEntitySection).mock.calls).toEqual([
      [REF, "a"],
      [OTHER, "b"],
    ]);
  });
  it("tags a section with its group", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(page([section("a", { group: "Delivery" })])));
    render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(headings()).toEqual(["A"]));
    expect(document.querySelector(".entity-sections .widget-head .group-tag")?.textContent).toBe("Delivery");
  });
});
