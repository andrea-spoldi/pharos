import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { createMemoryHistory, MemoryRouter, Route } from "@solidjs/router";
import { createSignal } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type EntityDetail, type EntityRelation } from "../bindings";
import { IpcError } from "../ipc";
import { EntityPage } from "./EntityPage";

vi.mock("../bindings", () => ({
  commands: {
    getEntity: vi.fn(),
    openEntityLink: vi.fn(),
    entitySections: vi.fn(),
    runEntitySection: vi.fn(),
    markSectionsSeen: vi.fn(),
    setSectionChoice: vi.fn(),
    saveSectionChoices: vi.fn(),
  },
}));

const ok = <T,>(data: T) => ({ status: "ok" as const, data });
const err = (kind: "unknownEntity" | "badRef", message = "no entity") => ({
  status: "error" as const,
  error: { kind, message },
});

const rel = (type: string, target: string, title: string | null, resolved = true): EntityRelation => ({
  type,
  target,
  target_kind: target.split(":")[0],
  target_title: resolved ? title : null,
  resolved,
});

function detail(ref: string, more: Partial<EntityDetail["summary"]>, rest: Partial<EntityDetail> = {}): EntityDetail {
  const [kind, path] = ref.split(":");
  const [namespace, name] = path.split("/");
  return {
    summary: {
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
      ...more,
    },
    file: "catalog/x.yaml",
    annotations: {},
    links: [],
    document: {},
    relations: [],
    ...rest,
  };
}

const payment = detail(
  "component:default/payment-service",
  {
    title: "Payment Service",
    description: "Handles card and SEPA payments",
    owner: "group:default/payments-team",
    system: "system:default/payments",
    lifecycle: "production",
    type: "service",
    tags: ["java", "payments"],
  },
  {
    links: [
      { url: "https://gitlab.com/example/payment-service", title: "Repository" },
      { url: "https://runbooks.acme.dev/payment-service", title: "Runbook" },
    ],
    document: { spec: { type: "service" } },
    relations: [
      rel("dependencyOf", "component:default/checkout", "Checkout"),
      rel("apiConsumedBy", "component:default/billing", "Billing"),
      rel("dependsOn", "component:default/ghost", null, false),
      rel("dependsOn", "resource:default/postgres-payments", "Postgres Payments"),
      rel("ownedBy", "group:default/payments-team", "Payments Team"),
      rel("partOf", "system:default/payments", "Payments"),
      rel("providesApi", "api:default/payments-api", "Payments API"),
    ],
  },
);

const team = detail(
  "group:default/payments-team",
  { description: "Card and SEPA payments" },
  {
    annotations: { "slack.com/channel": "payments-team", "pharos.io/oncall": "@payments-oncall" },
    document: { spec: { type: "team", profile: { displayName: "Payments Team", email: "payments@acme.dev" } } },
    relations: [
      rel("childOf", "group:default/engineering", "Engineering"),
      rel("hasMember", "user:default/jane", "Jane Doe"),
      rel("ownerOf", "api:default/payments-api", "Payments API"),
      rel("ownerOf", "component:default/ledger", "Ledger"),
      rel("ownerOf", "component:default/payment-service", "Payment Service"),
    ],
  },
);

const byRef: Record<string, EntityDetail> = { [payment.summary.ref]: payment, [team.summary.ref]: team };

describe("EntityPage", () => {
  beforeEach(() => {
    vi.mocked(commands.getEntity).mockReset();
    vi.mocked(commands.getEntity).mockImplementation(async (ref) => (byRef[ref] ? ok(byRef[ref]) : err("unknownEntity")));
    vi.mocked(commands.openEntityLink).mockReset();
    vi.mocked(commands.entitySections).mockReset().mockResolvedValue(ok({ page: null, team: null, mine: null, has_override: false, sections: [], presets: [] }));
  });

  it("shows the header with chips, owner and links", async () => {
    render(() => <EntityPage entityRef="component:default/payment-service" />);
    expect(await screen.findByRole("heading", { level: 1, name: "Payment Service" })).toBeTruthy();
    const title = within(document.querySelector(".entity-title") as HTMLElement);
    expect(title.getByText("Component · service")).toBeTruthy();
    expect(title.getByText("production").classList.contains("ok")).toBe(true);
    const crumbs = screen.getByRole("navigation", { name: "Breadcrumb" });
    expect(within(crumbs).getByRole("link", { name: "Components" }).getAttribute("href")).toBe("#/catalog/component");
    const meta = screen.getByTestId("entity-meta");
    expect(within(meta).getByRole("link", { name: "Payments Team" }).getAttribute("href")).toBe(
      "#/e/group/default/payments-team",
    );
    expect(within(meta).getByRole("button", { name: "Repository" })).toBeTruthy();
  });

  it("names Catalog in the breadcrumb without linking it, since it has no page of its own", async () => {
    render(() => <EntityPage entityRef="component:default/payment-service" />);
    await screen.findByRole("heading", { level: 1, name: "Payment Service" });
    const crumbs = screen.getByRole("navigation", { name: "Breadcrumb" });
    expect(crumbs.textContent).toContain("Catalog");
    expect(within(crumbs).queryByRole("link", { name: "Catalog" })).toBeNull();
  });

  it("opens a link by ref and index, and says when it could not", async () => {
    vi.mocked(commands.openEntityLink).mockResolvedValue(ok(false));
    render(() => <EntityPage entityRef="component:default/payment-service" />);
    fireEvent.click(await screen.findByRole("button", { name: "Runbook" }));
    expect(commands.openEntityLink).toHaveBeenCalledWith("component:default/payment-service", 1);
    expect(await screen.findByText("Could not open the link.")).toBeTruthy();
  });

  it("shows About", async () => {
    render(() => <EntityPage entityRef="component:default/payment-service" />);
    const about = await screen.findByRole("region", { name: "About" });
    expect(about.textContent).toContain("Handles card and SEPA payments");
    expect(within(about).getByText("java")).toBeTruthy();
    expect(within(about).getByText("payments")).toBeTruthy();
  });

  it("lists relations, with unresolved targets muted", async () => {
    render(() => <EntityPage entityRef="component:default/payment-service" />);
    const card = await screen.findByRole("region", { name: "Ownership & relations" });
    const list = (label: string) => within(card).getByText(label).nextElementSibling as HTMLElement;
    expect(within(list("Depends on")).getByRole("link", { name: "Postgres Payments" }).getAttribute("href")).toBe(
      "#/e/resource/default/postgres-payments",
    );
    const ghost = within(list("Depends on")).getByText(/ghost/);
    expect(ghost.closest("a")).toBeNull();
    expect(list("Depends on").textContent).toContain("not in catalog");
    expect(within(list("Used by")).getByRole("link", { name: "Checkout" })).toBeTruthy();
    expect(within(list("Used by")).getByRole("link", { name: "Billing" })).toBeTruthy();
    expect(within(list("Provides")).getByRole("link", { name: "Payments API" })).toBeTruthy();
    expect(within(card).queryByText("Consumes")).toBeNull();
  });

  it("shows the owner card from the owning group", async () => {
    render(() => <EntityPage entityRef="component:default/payment-service" />);
    const owner = await screen.findByTestId("owner-card");
    await waitFor(() => expect(owner.textContent).toContain("Payments Team"));
    expect(owner.textContent).toContain("payments-team");
    expect(owner.textContent).toContain("@payments-oncall");
  });

  it("mutes an owner that is not in the catalog", async () => {
    byRef["component:default/orphan"] = detail("component:default/orphan", {
      owner: "group:default/nobody",
      description: "Nobody's",
    });
    render(() => <EntityPage entityRef="component:default/orphan" />);
    const owner = await screen.findByTestId("owner-card");
    await waitFor(() => expect(owner.textContent).toContain("not in catalog"));
    expect(owner.textContent).toContain("group:default/nobody");
    expect(screen.getByRole("region", { name: "About" }).textContent).toContain("Nobody's");
  });

  it("a read error explains the fix: a sentence, Open Settings and collapsed details", async () => {
    vi.mocked(commands.getEntity).mockResolvedValue({ status: "error", error: { kind: "internal", message: "db locked" } } as never);
    const onSettings = vi.fn();
    render(() => <EntityPage entityRef="component:default/payment-service" recovery={{ onSettings }} />);
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("strong")!.textContent).toBe("Could not read this entity.");
    expect(alert.querySelector("details")!.open).toBe(false);
    fireEvent.click(within(alert).getByRole("button", { name: "Open Settings" }));
    expect(onSettings).toHaveBeenCalled();
  });

  it("shows not found with a way back", async () => {
    render(() => <EntityPage entityRef="component:default/nobody" />);
    expect(await screen.findByRole("heading", { name: "Not in the catalog" })).toBeTruthy();
    expect(screen.getByRole("link", { name: "Back to Components" }).getAttribute("href")).toBe("#/catalog/component");
  });

  it("treats a bad ref as not found", async () => {
    vi.mocked(commands.getEntity).mockResolvedValue(err("badRef"));
    render(() => <EntityPage entityRef="component:../x" />);
    expect(await screen.findByRole("heading", { name: "Not in the catalog" })).toBeTruthy();
  });

  it("reloads after a sync", async () => {
    const [version, setVersion] = createSignal(0);
    render(() => <EntityPage entityRef="component:default/payment-service" version={version()} />);
    await screen.findByRole("heading", { level: 1, name: "Payment Service" });
    vi.mocked(commands.getEntity).mockImplementation(async () => err("unknownEntity"));
    setVersion(1);
    expect(await screen.findByRole("heading", { name: "Not in the catalog" })).toBeTruthy();
  });

  it("names the owner by its profile display name first", async () => {
    byRef["group:default/titled"] = detail(
      "group:default/titled",
      { title: "titled-group" },
      { document: { spec: { profile: { displayName: "The Titled Team" } } } },
    );
    byRef["component:default/titled-owned"] = detail("component:default/titled-owned", {
      owner: "group:default/titled",
    });
    render(() => <EntityPage entityRef="component:default/titled-owned" />);
    const owner = await screen.findByTestId("owner-card");
    await waitFor(() => expect(owner.textContent).toContain("The Titled Team"));
  });

  it("shows a group's members and what it owns", async () => {
    render(() => <EntityPage entityRef="group:default/payments-team" />);
    expect(await screen.findByRole("heading", { level: 1, name: "Payments Team" })).toBeTruthy();
    const members = screen.getByRole("region", { name: "Members" });
    expect(within(members).getByRole("link", { name: "Jane Doe" }).getAttribute("href")).toBe("#/e/user/default/jane");
    const owns = screen.getByRole("region", { name: "Owns" });
    const components = within(owns).getByText("Components").nextElementSibling as HTMLElement;
    expect(within(components).getAllByRole("link").map((a) => a.textContent)).toEqual(["Ledger", "Payment Service"]);
    expect(within(owns).getByText("APIs")).toBeTruthy();
    const about = screen.getByRole("region", { name: "About" });
    expect(about.textContent).toContain("payments@acme.dev");
    expect(within(about).getByRole("link", { name: "Engineering" })).toBeTruthy();
    expect(screen.queryByRole("region", { name: "Ownership & relations" })).toBeNull();
  });

  it("shows sections below the baseline", async () => {
    const placement = {
      widget: "notes",
      container: false,
      title: null,
      x: 0,
      y: 0,
      w: 12,
      h: 1,
      manifest: {
        apiVersion: "pharos.io/v1alpha1",
        kind: "Widget",
        metadata: { name: "notes", title: null, version: null, description: null },
        spec: { source: null, refresh: null, inputs: {}, view: { type: "markdown", columns: [], content: "hi" }, permissions: { hosts: [] } },
      },
      status: { kind: "static" },
      inputs: {},
      typed_inputs: {},
      reads: null,
      id: null,
      children: [],
    };
    const notesSection = {
      id: "notes",
      title: "Notes",
      group: null,
      description: null,
      width: 12,
      default_on: true,
      enabled: true,
      missing_annotations: [],
      missing_fields: [],
      needs: {},
      placement,
    };
    vi.mocked(commands.entitySections).mockResolvedValue(ok({ page: "component", sections: [notesSection] } as never));
    const history = createMemoryHistory();
    history.set({ value: "/e" });
    render(() => (
      <MemoryRouter history={history}>
        <Route path="/e" component={() => <EntityPage entityRef="component:default/payment-service" />} />
      </MemoryRouter>
    ));
    const notes = await screen.findByText("Notes", { selector: ".widget-head strong" });
    const relations = screen.getByText("Ownership & relations");
    expect(relations.compareDocumentPosition(notes) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe("EntityPage Customize button", () => {
  const P = "component:default/payment-service";
  const sec = (id: string, over: Record<string, unknown> = {}) => ({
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
    placement: {
      widget: "notes",
      container: false,
      title: null,
      x: 0,
      y: 0,
      w: 12,
      h: 1,
      manifest: {
        apiVersion: "pharos.io/v1alpha1",
        kind: "Widget",
        metadata: { name: "notes", title: null, version: null, description: null },
        spec: { source: null, refresh: null, inputs: {}, view: { type: "markdown", columns: [], content: "hi" }, permissions: { hosts: [] } },
      },
      status: { kind: "static" },
      inputs: {},
      typed_inputs: {},
      reads: null,
      id: null,
      children: [],
    },
    ...over,
  });
  const view = (over: Record<string, unknown> = {}) => ({
    page: "service",
    team: "payments-team",
    mine: null,
    has_override: false,
    presets: [],
    sections: [sec("a"), sec("b"), sec("c", { missing_annotations: ["x/y"] })],
    ...over,
  });
  const renderPage = () => {
    const history = createMemoryHistory();
    history.set({ value: "/e" });
    render(() => (
      <MemoryRouter history={history}>
        <Route path="/e" component={() => <EntityPage entityRef={P} />} />
      </MemoryRouter>
    ));
  };
  const button = () => screen.findByRole("button", { name: /Customize.*on/ });

  beforeEach(() => {
    vi.mocked(commands.getEntity).mockReset();
    vi.mocked(commands.getEntity).mockImplementation(async (ref) => (byRef[ref] ? ok(byRef[ref]) : err("unknownEntity")));
    vi.mocked(commands.entitySections).mockReset();
  });

  it("shows Customize with the number of sections on", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view() as never));
    renderPage();
    expect((await button()).textContent).toContain("2 on");
  });

  it("names the button with a space before the count", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view() as never));
    renderPage();
    expect(await screen.findByRole("button", { name: "Customize 2 on" })).toBeTruthy();
  });

  it("has no Customize button without a page", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view({ page: null, sections: [] }) as never));
    renderPage();
    await screen.findByRole("heading", { level: 1, name: "Payment Service" });
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByRole("button", { name: /Customize.*on/ })).toBeNull();
    expect(screen.queryByText("Always shown")).toBeNull();
  });

  it("shows 0 on when every section is unavailable", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(
      ok(view({ sections: [sec("a", { missing_fields: ["system"] }), sec("b", { missing_annotations: ["x/y"] })] }) as never),
    );
    renderPage();
    expect((await button()).textContent).toContain("0 on");
  });

  it("names the scope in the tooltip", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view({ mine: true }) as never));
    renderPage();
    expect((await button()).getAttribute("title")).toBe("Your team owns this: showing your view for your team's components");
  });

  it("names the exception in the tooltip", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view({ mine: true, has_override: true }) as never));
    renderPage();
    expect((await button()).getAttribute("title")).toBe("Showing your view for Payment Service only");
  });

  it("names other teams and all components in the tooltip", async () => {
    vi.mocked(commands.entitySections).mockResolvedValueOnce(ok(view({ mine: false }) as never));
    renderPage();
    expect((await button()).getAttribute("title")).toBe("Owned by another team: showing your view for other teams' components");
  });

  it("names all components in the tooltip without a team", async () => {
    vi.mocked(commands.entitySections).mockResolvedValueOnce(ok(view({ mine: null, team: null }) as never));
    renderPage();
    expect((await button()).getAttribute("title")).toBe("Showing your view for all components");
  });

  it("shows a your team chip for my team's entities", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view({ mine: true }) as never));
    renderPage();
    await button();
    const title = document.querySelector(".entity-title") as HTMLElement;
    expect(within(title).getByText("your team")).toBeTruthy();
  });

  for (const mine of [false, null]) {
    it(`has no your team chip when mine is ${mine}`, async () => {
      vi.mocked(commands.entitySections).mockResolvedValue(ok(view({ mine }) as never));
      renderPage();
      await button();
      expect(within(document.querySelector(".entity-title") as HTMLElement).queryByText("your team")).toBeNull();
    });
  }

  it("tags the baseline cards Always shown", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view() as never));
    renderPage();
    await button();
    expect(within(screen.getByRole("region", { name: "About" })).getByText("Always shown")).toBeTruthy();
    expect(within(screen.getByRole("region", { name: "Ownership & relations" })).getByText("Always shown")).toBeTruthy();
  });

  it("loads sections once per entity", async () => {
    vi.mocked(commands.entitySections).mockResolvedValue(ok(view() as never));
    renderPage();
    await button();
    await screen.findByText("A", { selector: ".widget-head strong" });
    await new Promise((r) => setTimeout(r, 20));
    expect(commands.entitySections).toHaveBeenCalledTimes(1);
  });
});

describe("EntityPage Customize drawer", () => {
  const P = "component:default/payment-service";
  const view = (id: string) => ({
    page: "service",
    team: null,
    mine: null,
    has_override: false,
    presets: [],
    sections: [
      {
        id,
        title: id.toUpperCase(),
        group: null,
        description: null,
        width: 12,
        default_on: false,
        enabled: false,
        new: false,
        missing_annotations: [],
        missing_fields: [],
        needs: {},
        placement: { status: { kind: "static" } },
      },
    ],
  });
  beforeEach(() => {
    vi.mocked(commands.getEntity).mockReset();
    vi.mocked(commands.getEntity).mockImplementation(async (ref) => (byRef[ref] ? ok(byRef[ref]) : err("unknownEntity")));
    vi.mocked(commands.entitySections).mockReset().mockImplementation(async (ref) => ok(view(ref === P ? "a" : "z") as never));
    vi.mocked(commands.markSectionsSeen).mockReset().mockResolvedValue(ok(null));
    vi.mocked(commands.setSectionChoice).mockReset().mockResolvedValue(ok(null));
  });

  it("the hint opens the drawer, and closing returns focus to Customize", async () => {
    render(() => <EntityPage entityRef={P} />);
    const header = await screen.findByRole("button", { name: /Customize.*on/, expanded: false });
    const hintButton = await waitFor(() => {
      const b = document.querySelector(".empty-hint button");
      if (!b) throw new Error("no hint yet");
      return b as HTMLButtonElement;
    });
    fireEvent.click(hintButton);
    await screen.findByRole("complementary", { name: "Customize this page" });
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("complementary")).toBeNull());
    expect(document.activeElement).toBe(header);
  });

  it("opens and closes the drawer", async () => {
    render(() => <EntityPage entityRef={P} />);
    const button = await screen.findByRole("button", { name: /Customize.*on/ });
    fireEvent.click(button);
    const drawer = await screen.findByRole("complementary", { name: "Customize this page" });
    expect(button.getAttribute("aria-expanded")).toBe("true");
    expect(document.activeElement).toBe(within(drawer).getByRole("heading", { name: "Customize this page" }));
    expect(screen.getByTestId("entity-page").classList.contains("with-drawer")).toBe(true);
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("complementary")).toBeNull());
    expect(document.activeElement).toBe(button);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalledTimes(2));
  });

  it("switching entity with the drawer open shows the new entity", async () => {
    const LEDGER = "component:default/ledger";
    byRef[LEDGER] = detail(LEDGER, { title: "Ledger" });
    const [ref, setRef] = createSignal(P);
    render(() => <EntityPage entityRef={ref()} />);
    fireEvent.click(await screen.findByRole("button", { name: /Customize.*on/ }));
    await screen.findByRole("checkbox", { name: "Show A" });
    setRef(LEDGER);
    const z = await screen.findByRole("checkbox", { name: "Show Z" });
    expect(screen.queryByRole("checkbox", { name: "Show A" })).toBeNull();
    fireEvent.click(z);
    await waitFor(() => expect(commands.setSectionChoice).toHaveBeenCalledWith(LEDGER, "all", "z", true));
    expect(vi.mocked(commands.setSectionChoice).mock.calls.every(([r]) => r === LEDGER)).toBe(true);
  });

  it("a save in flight when the entity changes stays with its entity", async () => {
    const LEDGER = "component:default/ledger";
    byRef[LEDGER] = detail(LEDGER, { title: "Ledger" });
    let resolve!: (v: unknown) => void;
    vi.mocked(commands.setSectionChoice).mockImplementationOnce(() => new Promise((r) => (resolve = r)) as never);
    const [ref, setRef] = createSignal(P);
    render(() => <EntityPage entityRef={ref()} />);
    fireEvent.click(await screen.findByRole("button", { name: /Customize.*on/ }));
    fireEvent.click(await screen.findByRole("checkbox", { name: "Show A" }));
    setRef(LEDGER);
    const z = (await screen.findByRole("checkbox", { name: "Show Z" })) as HTMLInputElement;
    expect(z.disabled).toBe(false);
    resolve(ok(null));
    fireEvent.click(z);
    await waitFor(() => expect(commands.setSectionChoice).toHaveBeenCalledTimes(2));
    expect(vi.mocked(commands.setSectionChoice).mock.calls.map(([r, , id]) => [r, id])).toEqual([
      [P, "a"],
      [LEDGER, "z"],
    ]);
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.getByRole("checkbox", { name: "Show Z" })).toBeTruthy();
  });

  it("closes the drawer on an entity without a page, and keeps it closed after", async () => {
    const LEDGER = "component:default/ledger";
    const BARE = "component:default/bare";
    byRef[LEDGER] = detail(LEDGER, { title: "Ledger" });
    byRef[BARE] = detail(BARE, { title: "Bare" });
    vi.mocked(commands.entitySections).mockImplementation(async (r) =>
      ok((r === BARE ? { page: null, team: null, mine: null, has_override: false, sections: [] } : view(r === P ? "a" : "z")) as never),
    );
    const [ref, setRef] = createSignal(P);
    render(() => <EntityPage entityRef={ref()} />);
    fireEvent.click(await screen.findByRole("button", { name: /Customize.*on/ }));
    await screen.findByRole("complementary");
    setRef(BARE);
    await waitFor(() => expect(commands.entitySections).toHaveBeenCalledWith(BARE));
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.queryByRole("button", { name: /Customize.*on/ })).toBeNull();
    setRef(LEDGER);
    const button = await screen.findByRole("button", { name: /Customize.*on/ });
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("complementary")).toBeNull();
  });
});

void IpcError;
