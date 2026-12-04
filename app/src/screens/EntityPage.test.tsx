import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { createMemoryHistory, MemoryRouter, Route } from "@solidjs/router";
import { createSignal } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type EntityDetail, type EntityRelation } from "../bindings";
import { IpcError } from "../ipc";
import { EntityPage } from "./EntityPage";

vi.mock("../bindings", () => ({
  commands: { getEntity: vi.fn(), openEntityLink: vi.fn(), entitySections: vi.fn(), runEntitySection: vi.fn() },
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
    vi.mocked(commands.entitySections).mockReset().mockResolvedValue(ok({ page: null, team: null, mine: null, has_override: false, sections: [] }));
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

void IpcError;
