import { createMemoryHistory, MemoryRouter, Route } from "@solidjs/router";
import { render as renderUi, screen, waitFor } from "@solidjs/testing-library";
import { createSignal, type JSX } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type EntitySectionView, type EntitySections as Sections, type PlacementView } from "../bindings";
import { EntitySections } from "./EntitySections";
import { createEntitySections } from "../entitySections";
import type { Recovery } from "./LoadError";

/** The page-level wiring: one shared load, handed to the cards. */
function Loaded(props: { entityRef: string; version?: number; onCustomize?: () => void; recovery?: Recovery }) {
  const data = createEntitySections(
    () => props.entityRef,
    () => props.version,
  );
  return <EntitySections data={data} version={props.version} onCustomize={props.onCustomize} recovery={props.recovery} />;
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

  const spans = () => Array.from(document.querySelectorAll<HTMLElement>(".entity-sections article")).map((a) => a.style.gridColumn);
  const sized = (id: string, w: number, over: Partial<EntitySectionView> = {}) => section(id, { width: w, placement: placement({ w }), ...over });

  it("uses each section's width", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(page([sized("a", 7), sized("b", 5)])));
    render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(headings()).toEqual(["A", "B"]));
    expect(spans()).toEqual(["span 7", "span 5"]);
  });

  it("fills rows from the sections shown", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(
      ok(page([sized("a", 7), sized("off", 5, { enabled: false }), sized("b", 12), sized("c", 5)])),
    );
    render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(headings()).toEqual(["A", "B", "C"]));
    expect(spans()).toEqual(["span 12", "span 12", "span 12"]);
  });

  const hint = () => document.querySelector(".empty-hint");

  it("shows the baseline-only hint when nothing is shown", async () => {
    const onCustomize = vi.fn();
    vi.mocked(commands.entitySections).mockResolvedValue(
      ok(page([section("a", { enabled: false }), section("b", { missing_annotations: ["x/y"] })])),
    );
    render(() => <Loaded entityRef={REF} version={1} onCustomize={onCustomize} />);
    await waitFor(() => expect(hint()?.textContent).toContain("Only the baseline is shown. Nothing else runs for this component."));
    screen.getByRole("button", { name: "Customize" }).click();
    expect(onCustomize).toHaveBeenCalledTimes(1);
  });

  it("no hint while loading, on error, or without a page", async () => {
    let release: () => void = () => {};
    vi.mocked(commands.entitySections).mockImplementationOnce(async () => {
      await new Promise<void>((r) => (release = r));
      return ok(page([section("a", { enabled: false })]));
    });
    const { unmount } = render(() => <Loaded entityRef={REF} version={1} />);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalled());
    expect(hint()).toBeNull();
    release();
    await waitFor(() => expect(hint()).not.toBeNull());
    unmount();

    vi.mocked(commands.entitySections).mockResolvedValue({ status: "error", error: { kind: "internal", message: "x" } } as never);
    const second = render(() => <Loaded entityRef={REF} version={1} />);
    await screen.findByRole("alert");
    expect(hint()).toBeNull();
    second.unmount();

    vi.mocked(commands.entitySections).mockResolvedValue(ok({ page: null, team: null, mine: null, has_override: false, sections: [], presets: [] }));
    render(() => <Loaded entityRef={REF} version={2} />);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalledTimes(3));
    await new Promise((r) => setTimeout(r, 10));
    expect(hint()).toBeNull();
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

  it("a load error offers Sync now", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue({ status: "error", error: { kind: "internal", message: "db locked" } } as never);
    const onSync = vi.fn();
    render(() => <Loaded entityRef={REF} version={1} recovery={{ onSync, onSettings: () => {} }} />);
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("details")!.open).toBe(false);
    alert.querySelector<HTMLButtonElement>("button")!.click();
    expect(onSync).toHaveBeenCalled();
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
