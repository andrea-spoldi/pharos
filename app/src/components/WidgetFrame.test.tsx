import { createMemoryHistory, MemoryRouter, Route } from "@solidjs/router";
import { cleanup, fireEvent, render as renderUi, screen, waitFor } from "@solidjs/testing-library";
import { createSignal, type JSX } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type WidgetData, type PlacementView, type WidgetSpec } from "../bindings";
import { WidgetFrame } from "./WidgetFrame";

vi.mock("../bindings", () => ({ commands: { runPlacement: vi.fn(), approveWidget: vi.fn(), reportWidget: vi.fn(), setPlacementInputs: vi.fn() } }));

window.scrollTo = vi.fn() as typeof window.scrollTo;

let history = createMemoryHistory();
/** The frame links to Settings, so it renders inside a router. */
const render = (ui: () => JSX.Element) => {
  history = createMemoryHistory();
  history.set({ value: "/d/home" });
  return renderUi(() => (
    <MemoryRouter history={history}>
      <Route path={["/d/:id", "/settings"]} component={ui} />
    </MemoryRouter>
  ));
};

const ok = <T,>(data: T) => ({ status: "ok" as const, data });

function placement(
  over: Partial<PlacementView>,
  source: WidgetSpec["source"] = { type: "file", path: "../../catalog/services/", glob: "*.yaml" },
  view: WidgetSpec["view"] = { type: "table", columns: [{ field: "metadata.name", label: "Service" }], content: null },
): PlacementView {
  return {
    widget: "service-catalog",
    container: false,
    title: null,
    x: 0,
    y: 0,
    w: 8,
    h: 4,
    manifest: {
      apiVersion: "pharos.io/v1alpha1",
      kind: "Widget",
      metadata: { name: "service-catalog", title: "Service Catalog", version: null, description: null },
      spec: { source, refresh: null, inputs: {}, view, permissions: { hosts: [] } },
    },
    status: { kind: "runnable" },
    inputs: {},
    typed_inputs: {},
    reads: "catalog/services/*.yaml",
    id: null,
    children: [],
    ...over,
  };
}

const slot = { dashboardId: "p:home", path: [2] };

const rows: WidgetData = { rows: [{ metadata: { name: "payment-service" }, _source: "p.yaml" }], truncated: false };

describe("WidgetFrame", () => {
  beforeEach(() => {
    vi.mocked(commands.runPlacement).mockReset().mockResolvedValue(ok(rows));
  });

  it("names a missing widget without running it", () => {
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({ widget: "ghost", manifest: null, status: { kind: "missing" } })} version={0} />);
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("Missing widget");
    expect(alert.textContent).toContain("This dashboard places ghost, which the platform repo doesn't define.");
    expect(screen.getByText("ghost", { selector: "header *" })).toBeTruthy();
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("lists what setup is needed", () => {
    render(() => (
      <WidgetFrame onApproved={() => {}} slot={slot}
        placement={placement({ status: { kind: "needsSetup", inputs: ["team"], secrets: ["GITLAB_TOKEN"], placement_inputs: [] } })}
        version={0}
      />
    ));
    expect(screen.getByText("Needs setup")).toBeTruthy();
    expect(document.body.textContent).toContain("Needs your team · Needs secret GITLAB_TOKEN");
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("names inputs by the platform's label when it has one", () => {
    render(() => (
      <WidgetFrame onApproved={() => {}} slot={slot}
        placement={placement({ status: { kind: "needsSetup", inputs: ["team", "region"], secrets: [], placement_inputs: [] } })}
        version={0}
        inputLabel={(key) => (key === "team" ? "Your team" : null)}
      />
    ));
    expect(document.body.textContent).toContain("Needs Your team · Needs your region");
  });

  it("says what is not available yet", () => {
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({ status: { kind: "notAvailable", feature: "command sources" } })} version={0} />);
    expect(screen.getByText("Not available yet")).toBeTruthy();
    expect(screen.getByText("command sources arrive in a later version.")).toBeTruthy();
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("renders a runnable kv placement as a definition list", async () => {
    const p = placement({}, { type: "command", executable: "aws", args: [], timeout: null, rows: null }, { type: "kv", columns: [], content: null });
    const { container } = render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={p} version={0} />);
    await waitFor(() => expect(container.querySelector("dl.kv")).toBeTruthy());
  });

  it("renders static markdown", () => {
    const p = placement({ status: { kind: "static" }, reads: null }, null, {
      type: "markdown",
      columns: [],
      content: "# Welcome to ACME",
    });
    const { container } = render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={p} version={0} />);
    expect(container.querySelector("h3")?.textContent).toBe("Welcome to ACME");
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("renders a runnable markdown placement from the fetched text", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue(ok({ rows: [{ value: "# Fetched" }], truncated: false }));
    const p = placement({}, { type: "file", path: "docs/README.md", glob: null }, { type: "markdown", columns: [], content: null });
    const { container } = render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={p} version={0} />);
    await waitFor(() => expect(container.querySelector("h3")?.textContent).toBe("Fetched"));
  });

  it("shows a skeleton, then the data", async () => {
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
    expect(screen.getByLabelText("Loading").getAttribute("aria-busy")).toBe("true");
    expect(await screen.findByText("payment-service")).toBeTruthy();
    expect(screen.queryByLabelText("Loading")).toBeNull();
    expect(screen.getByText("Service Catalog")).toBeTruthy();
    expect(commands.runPlacement).toHaveBeenCalledWith("p:home", [2]);
  });

  it("says where it looked when there are no rows", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue(ok({ rows: [], truncated: false }));
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
    await waitFor(() => expect(document.body.textContent).toContain("No data in catalog/services/*.yaml."));
  });

  it("explains a refused run with collapsed details", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue({
      status: "error",
      error: { kind: "permissionDenied", message: "path leaves the repository root" },
    });
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Access denied");
    expect(alert.querySelector("details summary")?.textContent).toBe("Details");
    expect(alert.querySelector("details pre")?.textContent).toBe("path leaves the repository root");
  });

  it("says the source was empty when it reads no files", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue(ok({ rows: [], truncated: false }));
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({ reads: null })} version={0} />);
    await waitFor(() => expect(document.body.textContent).toContain("The source returned no rows."));
  });

  it("sends a refused token to Settings", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue({
      status: "error",
      error: { kind: "permissionDenied", message: "https://gitlab.com answered 401: {\"message\":\"401 Unauthorized\"}" },
    });
    const http: WidgetSpec["source"] = { type: "http", url: "https://gitlab.com/api/v4/projects" };
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({ reads: null }, http)} version={0} />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Access denied");
    expect(alert.textContent).toContain("The service refused the request. Check the secrets this widget uses.");
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    await waitFor(() => expect(history.get()).toBe("/settings"));
  });

  it("sends a program that was not found to the search path in Settings", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue({
      status: "error",
      error: { kind: "executableNotFound", message: "`kubectl` was not found in /usr/bin, /bin" },
    });
    const cmd: WidgetSpec["source"] = { type: "command", executable: "kubectl", args: [], timeout: null };
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({ reads: null }, cmd)} version={0} />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Program not found");
    expect(alert.textContent).toContain("Add the folder that contains it to the program search path in Settings.");
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    await waitFor(() => expect(history.get()).toBe("/settings?focus=search-path"));
  });

  it("shows a failed command's stderr without a Details toggle", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue({
      status: "error",
      error: { kind: "commandFailed", message: "`kubectl` exited with code 1: error: current-context is not set" },
    });
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("The command failed");
    expect(alert.querySelector("details")).toBeNull();
    expect(alert.querySelector("pre")?.textContent).toContain("current-context is not set");
  });

  it("titles an unreachable service", async () => {
    vi.mocked(commands.runPlacement).mockResolvedValue({
      status: "error",
      error: { kind: "network", message: "request to https://gitlab.acme failed: timed out" },
    });
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
    expect((await screen.findByRole("alert")).textContent).toContain("Could not reach the service");
    expect(screen.queryByRole("button", { name: "Open Settings" })).toBeNull();
  });

  it("keeps data visible while re-running", async () => {
    const [version, setVersion] = createSignal(0);
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={version()} />);
    await screen.findByText("payment-service");
    vi.mocked(commands.runPlacement).mockReturnValue(new Promise(() => {}));
    setVersion(1);
    await waitFor(() => expect(commands.runPlacement).toHaveBeenCalledTimes(2));
    expect(screen.getByText("payment-service")).toBeTruthy();
    expect(screen.queryByLabelText("Loading")).toBeNull();
  });

  it("needs setup links to the first missing field", async () => {
    render(() => (
      <WidgetFrame onApproved={() => {}} slot={slot}
        placement={placement({ status: { kind: "needsSetup", inputs: ["team"], secrets: ["GITLAB_TOKEN"], placement_inputs: [] } })}
        version={0}
      />
    ));
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    await waitFor(() => expect(history.get()).toBe("/settings?focus=input%3Ateam"));
  });

  it("links to the secret when no input is missing", async () => {
    render(() => (
      <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({ status: { kind: "needsSetup", inputs: [], secrets: ["GITLAB_TOKEN"], placement_inputs: [] } })} version={0} />
    ));
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    await waitFor(() => expect(decodeURIComponent(history.get())).toBe("/settings?focus=secret:GITLAB_TOKEN"));
  });

  it("renders_container_children_as_subgrid", async () => {
    const child = (name: string, path: number[]) =>
      placement({
        widget: name,
        manifest: {
          apiVersion: "pharos.io/v1alpha1",
          kind: "Widget",
          metadata: { name, title: name.toUpperCase(), version: null, description: null },
          spec: { source: null, refresh: null, inputs: {}, view: { type: "markdown", content: `hi ${name}` }, permissions: { hosts: [] } },
        },
        status: { kind: "static" },
        reads: null,
        w: 6,
        h: 2,
        x: path[0] * 6,
      });
    render(() => (
      <WidgetFrame
        onApproved={() => {}}
        slot={{ dashboardId: "p:home", path: [3] }}
        placement={placement({
          widget: "pair",
          status: { kind: "runnable" },
          manifest: {
            apiVersion: "pharos.io/v1alpha1",
            kind: "Widget",
            metadata: { name: "pair", title: "Pair", version: null, description: null },
            spec: { source: null, refresh: null, inputs: {}, view: null, permissions: { hosts: [] } },
          },
          container: true,
          children: [child("one", [0]), child("two", [1])],
        })}
        version={0}
      />
    ));
    const sub = screen.getByRole("region", { name: "Pair" });
    expect(sub.querySelectorAll("article.widget").length).toBe(2);
    expect(screen.getByText("ONE", { selector: "header *" })).toBeTruthy();
    expect(screen.getByText("TWO", { selector: "header *" })).toBeTruthy();
    // The container itself is not run, nor shows the leaf status switch.
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("runs container children by parent path plus child index", async () => {
    const leaf = (name: string) => placement({ widget: name });
    render(() => (
      <WidgetFrame
        onApproved={() => {}}
        slot={{ dashboardId: "p:home", path: [3] }}
        placement={placement({ widget: "pair", container: true, children: [leaf("a"), leaf("b")] })}
        version={0}
      />
    ));
    await waitFor(() => expect(commands.runPlacement).toHaveBeenCalledTimes(2));
    expect(vi.mocked(commands.runPlacement).mock.calls).toEqual([
      ["p:home", [3, 0]],
      ["p:home", [3, 1]],
    ]);
  });

  it("says so when a leaf has no view", () => {
    render(() => (
      <WidgetFrame
        onApproved={() => {}}
        slot={slot}
        placement={placement({ status: { kind: "static" } }, null, null)}
        version={0}
      />
    ));
    expect(screen.getByText("No view")).toBeTruthy();
  });

  describe("user groups", () => {
    const edit = () => ({ editable: true, onAdd: vi.fn(), onRename: vi.fn(), onRemove: vi.fn() });
    const group = (over: Partial<PlacementView>) =>
      placement({ widget: "group", container: true, title: "Ops", manifest: null, status: { kind: "static" }, reads: null, id: 7, ...over });

    it("renders an empty group as a titled sub-grid with an Add widget control", () => {
      const e = edit();
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={group({ children: [] })} version={0} edit={e} />);
      const sub = screen.getByRole("region", { name: "Ops" });
      expect(sub.classList.contains("subgrid")).toBe(true);
      expect(screen.getByText("Ops", { selector: "header *" })).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Add widget to Ops" }));
      expect(e.onAdd).toHaveBeenCalledWith(7);
      expect(screen.queryByText("No view")).toBeNull();
    });

    it("offers no group controls when not editing", () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={group({ children: [] })} version={0} />);
      expect(screen.getByRole("region", { name: "Ops" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: /Add widget/ })).toBeNull();
      expect(screen.queryByRole("button", { name: /Rename/ })).toBeNull();
    });

    it("wires rename and remove on the group, and remove on a member", () => {
      const e = edit();
      const member = placement({ widget: "welcome", manifest: null, status: { kind: "missing" }, reads: null, id: 9 });
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={group({ children: [member] })} version={0} edit={e} />);
      const sub = screen.getByRole("region", { name: "Ops" });
      expect(sub.querySelectorAll("article.widget").length).toBe(1);
      fireEvent.click(screen.getByRole("button", { name: "Remove welcome" }));
      expect(e.onRemove).toHaveBeenCalledWith(9, "welcome");
      fireEvent.click(screen.getByRole("button", { name: "Rename Ops" }));
      expect(e.onRename).toHaveBeenCalledWith(7, "Ops");
      fireEvent.click(screen.getByRole("button", { name: "Remove Ops" }));
      expect(e.onRemove).toHaveBeenCalledWith(7, "Ops");
    });
  });

  describe("needs approval", () => {
    const needs: PlacementView["status"] = { kind: "needsApproval", added: { hosts: ["https://api.example.com"] } };
    const blocked = (over: Partial<PlacementView> = {}) =>
      placement({ status: needs, ...over });

    beforeEach(() => {
      vi.mocked(commands.approveWidget).mockReset().mockResolvedValue(ok(null));
    });

    it("shows the added capabilities and does not run", () => {
      render(() => <WidgetFrame slot={slot} placement={blocked()} version={0} onApproved={() => {}} />);
      expect(screen.getByText("Needs approval")).toBeTruthy();
      expect(screen.getByText("This widget now wants to:")).toBeTruthy();
      expect(document.body.textContent).toContain("api.example.com");
      expect(commands.runPlacement).not.toHaveBeenCalled();
    });

    it("Approve calls approveWidget with the widget name then onApproved", async () => {
      const onApproved = vi.fn();
      render(() => <WidgetFrame slot={slot} placement={blocked()} version={0} onApproved={onApproved} />);
      fireEvent.click(screen.getByRole("button", { name: "Approve" }));
      await waitFor(() => expect(onApproved).toHaveBeenCalledTimes(1));
      expect(commands.approveWidget).toHaveBeenCalledWith("service-catalog");
    });

    it("a failed approve shows the error", async () => {
      vi.mocked(commands.approveWidget).mockResolvedValue({ status: "error", error: { kind: "internal", message: "boom" } });
      const onApproved = vi.fn();
      render(() => <WidgetFrame slot={slot} placement={blocked()} version={0} onApproved={onApproved} />);
      fireEvent.click(screen.getByRole("button", { name: "Approve" }));
      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toContain("boom");
      expect(onApproved).not.toHaveBeenCalled();
    });

    describe("report to platform team", () => {
      const report = () => fireEvent.click(screen.getByRole("button", { name: "Report to platform team" }));
      const renderBlocked = () =>
        render(() => <WidgetFrame slot={slot} placement={blocked()} version={0} onApproved={() => {}} />);
      const writeText = vi.fn();
      beforeEach(() => {
        vi.mocked(commands.reportWidget).mockReset();
        writeText.mockReset();
        vi.stubGlobal("navigator", Object.create(navigator, { clipboard: { value: { writeText }, configurable: true } }));
      });
      afterEach(() => {
        vi.unstubAllGlobals();
      });

      it("Report opens in the browser", async () => {
        vi.mocked(commands.reportWidget).mockResolvedValue(ok({ opened: true, text: "t" }));
        renderBlocked();
        report();
        const status = await screen.findByRole("status");
        expect(status.textContent).toContain("Opened in your browser — send it from there.");
        expect(commands.reportWidget).toHaveBeenCalledWith("service-catalog");
        expect(commands.approveWidget).not.toHaveBeenCalled();
        expect(screen.getByText("Needs approval")).toBeTruthy();
      });

      it("Report copies when there is no link", async () => {
        vi.mocked(commands.reportWidget).mockResolvedValue(ok({ opened: false, text: "the report" }));
        writeText.mockResolvedValue(undefined);
        renderBlocked();
        report();
        const status = await screen.findByRole("status");
        expect(status.textContent).toContain("Copied — paste it to your platform team.");
        expect(writeText).toHaveBeenCalledWith("the report");
      });

      it("Report shows the text when copying fails", async () => {
        vi.mocked(commands.reportWidget).mockResolvedValue(ok({ opened: false, text: "the report" }));
        writeText.mockRejectedValue(new Error("denied"));
        renderBlocked();
        report();
        expect(await screen.findByText("Copy this and send it to your platform team:")).toBeTruthy();
        const box = screen.getByRole("textbox") as HTMLTextAreaElement;
        expect(box.value).toBe("the report");
        expect(box.readOnly).toBe(true);
      });

      it("Report error shows inline", async () => {
        vi.mocked(commands.reportWidget).mockResolvedValue({
          status: "error",
          error: { kind: "nothingToReport", message: "nothing to report" },
        });
        renderBlocked();
        report();
        const alert = await screen.findByRole("alert");
        expect(alert.textContent).toContain("nothing to report");
      });
    });

    it("a container with needsApproval renders its children and has no Approve of its own", () => {
      const child = blocked({ widget: "child", title: "Child" });
      render(() => (
        <WidgetFrame
          slot={slot}
          placement={blocked({ container: true, title: "Group", children: [child] })}
          version={0}
          onApproved={() => {}}
        />
      ));
      expect(screen.getAllByRole("button", { name: "Approve" })).toHaveLength(1);
      expect(screen.getAllByText("Needs approval")).toHaveLength(1);
    });
  });

  describe("refresh controls", () => {
    it("header_shows_updated_and_refresh", async () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
      await screen.findByText("payment-service");
      expect(await screen.findByText("updated just now")).toBeTruthy();
      expect(screen.getByRole("button", { name: "Refresh Service Catalog" })).toBeTruthy();
    });

    it("manual_refresh_reruns", async () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
      await screen.findByText("payment-service");
      const button = await screen.findByRole("button", { name: "Refresh Service Catalog" });
      await waitFor(() => expect((button as HTMLButtonElement).disabled).toBe(false));
      fireEvent.click(button);
      await waitFor(() => expect(commands.runPlacement).toHaveBeenCalledTimes(2));
      expect(vi.mocked(commands.runPlacement).mock.calls).toEqual([
        ["p:home", [2]],
        ["p:home", [2]],
      ]);
    });

    it("refresh_disabled_while_running", async () => {
      vi.mocked(commands.runPlacement).mockReturnValue(new Promise(() => {}));
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={placement({})} version={0} />);
      const button = await screen.findByRole("button", { name: "Refresh Service Catalog" });
      expect((button as HTMLButtonElement).disabled).toBe(true);
      expect(screen.queryByText(/^updated/)).toBeNull();
    });

    it("no_refresh_controls_for_needs_setup", () => {
      render(() => (
        <WidgetFrame onApproved={() => {}} slot={slot}
          placement={placement({ status: { kind: "needsSetup", inputs: ["team"], secrets: [], placement_inputs: [] } })}
          version={0}
        />
      ));
      expect(screen.queryByRole("button", { name: /^Refresh/ })).toBeNull();
      expect(screen.queryByText(/^updated/)).toBeNull();
    });
  });

  describe("placement inputs", () => {
    const withInputs = (over: Partial<PlacementView>): PlacementView => {
      const p = placement(over);
      p.manifest!.spec.inputs = { namespace: { type: "string", required: true, label: "Namespace" } };
      return p;
    };
    const setup = (placement_inputs: string[], inputs: string[] = []) =>
      ({ kind: "needsSetup" as const, inputs, secrets: [], placement_inputs });
    const edit = { editable: true, onAdd: vi.fn(), onRename: vi.fn(), onRemove: vi.fn() };
    const own = { dashboardId: "u:1", path: [0] };

    it("platform_placement_shows_ask_your_team", () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={slot} placement={withInputs({ status: setup(["namespace"]) })} version={0} />);
      expect(document.body.textContent).toContain("This dashboard doesn't set namespace; ask your platform team.");
      expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
    });

    it("own_placement_shows_form_outside_edit_mode", () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={own} placement={withInputs({ id: 3, status: setup(["namespace"]) })} version={0} />);
      expect(screen.getByLabelText(/Namespace/)).toBeTruthy();
      expect(screen.getByRole("button", { name: "Save" })).toBeTruthy();
    });

    it("open_settings_hidden_when_only_placement_inputs_missing", () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={own} placement={withInputs({ id: 3, status: setup(["namespace"]) })} version={0} />);
      expect(screen.queryByRole("button", { name: "Open Settings" })).toBeNull();
    });

    it("open_settings_shown_with_user_inputs_missing", () => {
      render(() => <WidgetFrame onApproved={() => {}} slot={own} placement={withInputs({ id: 3, status: setup(["namespace"], ["team"]) })} version={0} />);
      expect(screen.getByRole("button", { name: "Open Settings" })).toBeTruthy();
    });

    it("saving_inputs_on_a_runnable_card_reruns_it", async () => {
      vi.mocked(commands.setPlacementInputs).mockReset().mockResolvedValue(ok({} as never));
      const onApproved = vi.fn();
      render(() => <WidgetFrame onApproved={onApproved} slot={own} edit={edit} placement={withInputs({ id: 3 })} version={0} />);
      await screen.findByText("payment-service");
      expect(commands.runPlacement).toHaveBeenCalledTimes(1);
      fireEvent.click(screen.getByRole("button", { name: "Inputs for Service Catalog" }));
      fireEvent.input(screen.getByLabelText(/Namespace/), { target: { value: "payments-team" } });
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await waitFor(() => expect(onApproved).toHaveBeenCalled());
      await waitFor(() => expect(commands.runPlacement).toHaveBeenCalledTimes(2));
      expect(vi.mocked(commands.runPlacement).mock.calls[1]).toEqual(["u:1", [0]]);
    });

    it("inputs_link_only_in_edit_mode_on_declared_leaves", async () => {
      const view = (over: Partial<PlacementView>, e?: typeof edit) =>
        render(() => <WidgetFrame onApproved={() => {}} slot={own} edit={e} placement={withInputs(over)} version={0} />);
      const first = view({ id: 3 }, edit);
      const link = await screen.findByRole("button", { name: "Inputs for Service Catalog" });
      expect(screen.queryByLabelText(/Namespace/)).toBeNull();
      fireEvent.click(link);
      expect(screen.getByLabelText(/Namespace/)).toBeTruthy();
      first.unmount();
      view({ id: 3 }, { ...edit, editable: false });
      await screen.findByText("payment-service");
      expect(screen.queryByRole("button", { name: /^Inputs for/ })).toBeNull();
      cleanup();
      render(() => <WidgetFrame onApproved={() => {}} slot={own} edit={edit} placement={placement({ id: 3 })} version={0} />);
      await screen.findByText("payment-service");
      expect(screen.queryByRole("button", { name: /^Inputs for/ })).toBeNull();
    });
  });

  it("runs an injected fetch instead of runPlacement", async () => {
    const fetch = vi.fn().mockResolvedValue(rows);
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} run={{ key: "k", fetch }} placement={placement({})} version={0} />);
    expect(await screen.findByText("payment-service")).toBeTruthy();
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(commands.runPlacement).not.toHaveBeenCalled();
  });

  it("re-runs an injected fetch when the version changes", async () => {
    const fetch = vi.fn().mockResolvedValue(rows);
    const [version, setVersion] = createSignal(1);
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} run={{ key: "k", fetch }} placement={placement({})} version={version()} />);
    await screen.findByText("payment-service");
    setVersion(2);
    await waitFor(() => expect(fetch).toHaveBeenCalledTimes(2));
  });

  it("flow frames span their width without a row", () => {
    const { container } = render(() => <WidgetFrame onApproved={() => {}} slot={slot} flow placement={placement({ w: 7, status: { kind: "static" }, reads: null })} version={0} />);
    const article = container.querySelector("article") as HTMLElement;
    expect(article.style.gridColumn).toBe("span 7");
    expect(article.style.gridRow).toBe("");
  });

  it("a heading overrides the widget title", () => {
    render(() => <WidgetFrame onApproved={() => {}} slot={slot} heading="CI/CD" placement={placement({ status: { kind: "static" }, reads: null })} version={0} />);
    expect(screen.getByText("CI/CD", { selector: "header *" })).toBeTruthy();
    expect(screen.queryByText("Service Catalog")).toBeNull();
  });

  it("a section's missing widget input asks the platform team", () => {
    render(() => (
      <WidgetFrame onApproved={() => {}} slot={slot} section
        placement={placement({ status: { kind: "needsSetup", inputs: [], secrets: [], placement_inputs: ["project"] } })}
        version={0}
      />
    ));
    expect(document.body.textContent).toContain("This section's widget needs project, which a section can't set; ask your platform team.");
    expect(document.body.textContent).not.toContain("This dashboard");
    expect(document.querySelector("form")).toBeNull();
  });
});
