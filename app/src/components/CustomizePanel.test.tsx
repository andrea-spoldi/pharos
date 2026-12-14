import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type EntitySectionView, type EntitySections } from "../bindings";
import { CustomizePanel, needsLine, presetOf } from "./CustomizePanel";

vi.mock("../bindings", () => ({
  commands: { setSectionChoice: vi.fn(), saveSectionChoices: vi.fn(), markSectionsSeen: vi.fn() },
}));

const REF = "component:default/payment-service";
const ok = <T,>(data: T) => ({ status: "ok" as const, data });

function section(id: string, over: Partial<EntitySectionView> = {}, status: unknown = { kind: "runnable" }): EntitySectionView {
  return {
    id,
    title: id.toUpperCase(),
    group: "Delivery",
    description: null,
    width: 12,
    default_on: false,
    enabled: false,
    new: false,
    missing_annotations: [],
    missing_fields: [],
    needs: {},
    placement: { status } as never,
    ...over,
  } as EntitySectionView;
}

const view = (over: Partial<EntitySections> = {}): EntitySections => ({
  page: "service",
  team: "payments-team",
  mine: true,
  has_override: false,
  sections: [section("a", { enabled: true }), section("b")],
  presets: [],
  ...over,
});

const panel = (v: EntitySections, extra: { onChanged?: () => void; onClose?: () => void } = {}) =>
  render(() => (
    <CustomizePanel
      entityRef={REF}
      name="payment-service"
      view={v}
      onChanged={extra.onChanged ?? (() => {})}
      onClose={extra.onClose ?? (() => {})}
    />
  ));

const scopes = () => screen.getAllByRole("radio").map((r) => r.closest("label")!.querySelector("span")!.firstChild!.textContent);
const checked = () => (screen.getAllByRole("radio") as HTMLInputElement[]).find((r) => r.checked)!.closest("label")!.querySelector("span")!.firstChild!.textContent;
const sw = (title: string) => screen.getByRole("checkbox", { name: `Show ${title}` }) as HTMLInputElement;

describe("CustomizePanel", () => {
  beforeEach(() => {
    vi.mocked(commands.setSectionChoice).mockReset().mockResolvedValue(ok(null));
    vi.mocked(commands.saveSectionChoices).mockReset().mockResolvedValue(ok(null));
    vi.mocked(commands.markSectionsSeen).mockReset().mockResolvedValue(ok(null));
  });

  it("lists Apply to for my team's component", () => {
    panel(view());
    expect(screen.getByRole("complementary", { name: "Customize this page" })).toBeTruthy();
    expect(scopes()).toEqual(["Components my team owns", "All components", "Only payment-service"]);
    expect(checked()).toBe("Components my team owns");
    expect(screen.getByText("Owned by payments-team")).toBeTruthy();
  });

  it("offers other teams' components for another team's entity", () => {
    panel(view({ mine: false }));
    expect(scopes()).toEqual(["Other teams' components", "All components", "Only payment-service"]);
    expect(screen.getByText("Owned by other teams")).toBeTruthy();
  });

  it("offers only All and Only without a team", async () => {
    panel(view({ mine: null, team: null }));
    expect(scopes()).toEqual(["All components", "Only payment-service"]);
    expect(checked()).toBe("All components");
    fireEvent.click(sw("B"));
    await waitFor(() => expect(commands.setSectionChoice).toHaveBeenCalledWith(REF, "all", "b", true));
    fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
    fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
    await new Promise((r) => setTimeout(r, 10));
    const targets = vi.mocked(commands.setSectionChoice).mock.calls.map((c) => c[1]);
    const saved = vi.mocked(commands.saveSectionChoices).mock.calls.map((c) => c[1]);
    expect([...targets, ...saved].some((t) => t === "mine" || t === "others")).toBe(false);
  });

  it("preselects Only when there is an exception", () => {
    panel(view({ has_override: true }));
    expect(checked()).toBe("Only payment-service");
  });

  it("shows the always-shown sections", () => {
    panel(view());
    const always = screen.getByRole("heading", { name: "Always shown" }).parentElement as HTMLElement;
    expect(always.textContent).toContain("About");
    expect(always.textContent).toContain("Ownership & relations");
  });

  it("groups sections with their needs line and badges", () => {
    panel(
      view({
        sections: [
          section("a", { enabled: true, new: true, needs: { hosts: ["https://gitlab.com"], executables: ["kubectl"] } }, { kind: "needsApproval", added: {} }),
          section("b", { group: "Docs", description: "Read the docs" }),
        ],
      }),
    );
    const delivery = screen.getByRole("heading", { name: "Delivery" }).parentElement as HTMLElement;
    expect(delivery.textContent).toContain("calls gitlab.com · runs kubectl");
    expect(within(delivery).getByText("New")).toBeTruthy();
    expect(within(delivery).getByText("Needs approval")).toBeTruthy();
    const docs = screen.getByRole("heading", { name: "Docs" }).parentElement as HTMLElement;
    expect(docs.textContent).toContain("Read the docs");
    expect(within(docs).queryByText("New")).toBeNull();
  });

  it("dims unavailable sections with the missing annotation", () => {
    panel(view({ sections: [section("a", { missing_annotations: ["gitlab.com/project-slug"] }), section("b", { missing_fields: ["system"] })] }));
    expect(sw("A").disabled).toBe(true);
    expect(sw("A").closest(".sec")!.classList.contains("unavailable")).toBe(true);
    expect(sw("A").closest(".sec")!.textContent).toContain("Not available: add the gitlab.com/project-slug annotation to this component");
    expect(sw("B").closest(".sec")!.textContent).toContain("Not available: this component has no system");
  });

  it("saves one section into the chosen scope", async () => {
    const onChanged = vi.fn();
    panel(view(), { onChanged });
    fireEvent.click(sw("B"));
    await waitFor(() => expect(commands.setSectionChoice).toHaveBeenCalledWith(REF, "mine", "b", true));
    await waitFor(() => expect(onChanged).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
    fireEvent.click(sw("A"));
    await waitFor(() => expect(commands.setSectionChoice).toHaveBeenLastCalledWith(REF, "all", "a", false));
    expect(commands.saveSectionChoices).not.toHaveBeenCalled();
  });

  it("disables a switch while it saves", async () => {
    let release: () => void = () => {};
    vi.mocked(commands.setSectionChoice).mockImplementation(() => new Promise((r) => (release = () => r(ok(null)))));
    panel(view());
    fireEvent.click(sw("B"));
    await waitFor(() => expect(sw("B").disabled).toBe(true));
    fireEvent.click(sw("B"));
    expect(commands.setSectionChoice).toHaveBeenCalledTimes(1);
    release();
    await waitFor(() => expect(sw("B").disabled).toBe(false));
  });

  it("shows an error when a save fails", async () => {
    vi.mocked(commands.setSectionChoice).mockResolvedValue({ status: "error", error: { kind: "internal", message: "db locked" } } as never);
    panel(view());
    fireEvent.click(sw("B"));
    expect((await screen.findByRole("alert")).textContent).toContain("db locked");
    expect(sw("B").checked).toBe(false);
  });

  it("leaving Only deletes the exception once", async () => {
    const onChanged = vi.fn();
    panel(view({ has_override: true }), { onChanged });
    fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
    await waitFor(() => expect(commands.saveSectionChoices).toHaveBeenCalledWith(REF, "entity", {}));
    // Back to Only and out again with the same (not yet reloaded) view: already deleted.
    fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
    fireEvent.click(screen.getByRole("radio", { name: /Components my team owns/ }));
    await new Promise((r) => setTimeout(r, 10));
    expect(commands.saveSectionChoices).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
  });

  it("leaving Only deletes an exception this drawer just made, before the reload", async () => {
    panel(view());
    fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
    fireEvent.click(sw("B"));
    await waitFor(() => expect(commands.setSectionChoice).toHaveBeenCalledWith(REF, "entity", "b", true));
    await waitFor(() => expect(sw("B").disabled).toBe(false));
    // The view still says has_override: false; the reload hasn't landed.
    fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
    await waitFor(() => expect(commands.saveSectionChoices).toHaveBeenCalledWith(REF, "entity", {}));
    expect(commands.saveSectionChoices).toHaveBeenCalledTimes(1);
  });

  it("leaving Only after a failed exception save calls nothing", async () => {
    vi.mocked(commands.setSectionChoice).mockResolvedValue({ status: "error", error: { kind: "io", message: "disk" } } as never);
    panel(view());
    fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
    fireEvent.click(sw("B"));
    await screen.findByRole("alert");
    fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
    await new Promise((r) => setTimeout(r, 10));
    expect(commands.saveSectionChoices).not.toHaveBeenCalled();
  });

  it("leaving Only without an exception calls nothing", async () => {
    panel(view());
    fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
    fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
    await new Promise((r) => setTimeout(r, 10));
    expect(commands.saveSectionChoices).not.toHaveBeenCalled();
    expect(commands.setSectionChoice).not.toHaveBeenCalled();
  });

  it("marks sections seen once on open", async () => {
    panel(view());
    await waitFor(() => expect(commands.markSectionsSeen).toHaveBeenCalledWith(REF));
    await new Promise((r) => setTimeout(r, 10));
    expect(commands.markSectionsSeen).toHaveBeenCalledTimes(1);
  });

  it("footer counts", () => {
    panel(
      view({
        sections: [
          section("a", { enabled: true, needs: { hosts: ["https://gitlab.com"] } }),
          section("b", { enabled: true, needs: { executables: ["kubectl"] } }, { kind: "needsApproval", added: {} }),
          section("c"),
          section("d", { missing_fields: ["system"] }),
        ],
      }),
    );
    const foot = document.querySelector(".drawer-foot") as HTMLElement;
    expect(foot.textContent).toContain("2 optional sections on · 1 make calls or run commands · 1 awaiting approval");
    expect(foot.textContent).toContain("Sections that are off don't run: no calls, no commands, no approval or setup prompts. 1 available section is off.");
  });

  it("footer does not count a section that only reads files as making calls", () => {
    panel(view({ sections: [section("a", { enabled: true, needs: { paths: ["catalog/services"] } })] }));
    const foot = document.querySelector(".drawer-foot") as HTMLElement;
    expect(foot.textContent).toContain("1 optional sections on · 0 make calls or run commands");
  });

  it("footer leaves out zero approvals and off sections", () => {
    panel(view({ sections: [section("a", { enabled: true })] }));
    const foot = document.querySelector(".drawer-foot") as HTMLElement;
    expect(foot.textContent).toContain("1 optional sections on · 0 make calls or run commands");
    expect(foot.textContent).not.toContain("awaiting approval");
    expect(foot.textContent).not.toContain("available section");
  });

  it("closes on Escape and on the close button", () => {
    const onClose = vi.fn();
    panel(view(), { onClose });
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});

describe("CustomizePanel across reloads", () => {
  beforeEach(() => {
    vi.mocked(commands.setSectionChoice).mockReset().mockResolvedValue(ok(null));
    vi.mocked(commands.saveSectionChoices).mockReset().mockResolvedValue(ok(null));
    vi.mocked(commands.markSectionsSeen).mockReset().mockResolvedValue(ok(null));
  });

  /** A panel whose onChanged hands it a fresh view (as the page's reload does). */
  const live = (first: EntitySections, next: () => EntitySections) => {
    const [v, setV] = createSignal(first);
    const onChanged = vi.fn(() => setV(next()));
    render(() => <CustomizePanel entityRef={REF} name="payment-service" view={v()} onChanged={onChanged} onClose={() => {}} />);
    return onChanged;
  };

  it("keeps focus on a switch after the reload", async () => {
    const onChanged = live(view(), () => view({ sections: [section("a", { enabled: true }), section("b", { enabled: true })] }));
    const b = sw("B");
    b.focus();
    fireEvent.click(b);
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    await waitFor(() => expect(sw("B").checked).toBe(true));
    expect(sw("B")).toBe(b);
    expect(document.activeElement).toBe(b);
  });

  it("keeps New badges while open", async () => {
    const onChanged = live(view({ sections: [section("a", { new: true }), section("b")] }), () =>
      view({ sections: [section("a", { new: false }), section("b", { enabled: true })] }),
    );
    expect(screen.getByText("New")).toBeTruthy();
    fireEvent.click(sw("B"));
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    await waitFor(() => expect(sw("B").checked).toBe(true));
    expect(screen.getByText("New")).toBeTruthy();
  });

  it("locks Apply to while a switch saves", async () => {
    let release: () => void = () => {};
    vi.mocked(commands.setSectionChoice).mockImplementation(() => new Promise((r) => (release = () => r(ok(null)))));
    panel(view());
    fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
    fireEvent.click(sw("B"));
    const all = screen.getByRole("radio", { name: /All components/ }) as HTMLInputElement;
    await waitFor(() => expect(all.disabled).toBe(true));
    release();
    await waitFor(() => expect(all.disabled).toBe(false));
  });
});

describe("needsLine", () => {
  describe("presets", () => {
    const withPresets = (over: Partial<EntitySections> = {}) =>
      view({
        sections: [section("a", { enabled: true }), section("b"), section("c", { enabled: true, missing_annotations: ["x/y"] })],
        presets: [
          { id: "dev", title: "Developer", description: "A and C", sections: ["a", "c"] },
          { id: "none", title: "Ownership", description: null, sections: [] },
        ],
        ...over,
      });
    const presetRadios = () =>
      within(screen.getByRole("group", { name: "Start from a preset" })).getAllByRole("radio") as HTMLInputElement[];
    const preset = (name: string) => screen.getByRole("radio", { name: new RegExp(`^${name}`) }) as HTMLInputElement;

    it("lists Apply to above presets, so the scope is chosen before a preset saves into it", () => {
      panel(withPresets());
      const group = screen.getByRole("group", { name: "Start from a preset" });
      const applyTo = screen.getByRole("group", { name: "Apply to" });
      expect(applyTo.compareDocumentPosition(group) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(presetRadios().map((r) => r.value)).toEqual(["dev", "none"]);
      expect(within(group).getByText("A and C")).toBeTruthy();
    });

    it("selects the preset that matches, unavailable sections included", () => {
      panel(withPresets());
      expect(preset("Developer").checked).toBe(true);
      expect(screen.queryByRole("radio", { name: /Custom/ })).toBeNull();
    });

    it("shows Custom when nothing matches", () => {
      panel(withPresets({ sections: [section("a", { enabled: true }), section("b"), section("c")] }));
      const custom = screen.getByRole("radio", { name: /Custom/ }) as HTMLInputElement;
      expect(custom.checked).toBe(true);
      expect(custom.disabled).toBe(true);
      expect(screen.getByText("Your own selection below")).toBeTruthy();
    });

    it("no preset group without presets", () => {
      panel(view());
      expect(screen.queryByRole("group", { name: "Start from a preset" })).toBeNull();
      expect(screen.queryByRole("radio", { name: /Custom/ })).toBeNull();
    });

    it("applying a preset saves every section into the chosen scope", async () => {
      const onChanged = vi.fn();
      panel(withPresets(), { onChanged });
      fireEvent.click(preset("Ownership"));
      await waitFor(() => expect(commands.saveSectionChoices).toHaveBeenCalledWith(REF, "mine", { a: false, b: false, c: false }));
      await waitFor(() => expect(onChanged).toHaveBeenCalled());
      fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
      fireEvent.click(preset("Developer"));
      await waitFor(() => expect(commands.saveSectionChoices).toHaveBeenCalledWith(REF, "all", { a: true, b: false, c: true }));
      expect(commands.saveSectionChoices).toHaveBeenCalledTimes(2);
    });

    it("locks presets, scopes and switches while a preset saves", async () => {
      let resolve!: (v: unknown) => void;
      vi.mocked(commands.saveSectionChoices).mockImplementationOnce(() => new Promise((r) => (resolve = r)) as never);
      panel(withPresets());
      fireEvent.click(preset("Ownership"));
      await waitFor(() => expect(preset("Developer").disabled).toBe(true));
      expect((screen.getByRole("radio", { name: /All components/ }) as HTMLInputElement).disabled).toBe(true);
      expect(sw("A").disabled).toBe(true);
      fireEvent.click(preset("Developer"));
      expect(commands.saveSectionChoices).toHaveBeenCalledTimes(1);
      resolve(ok(null));
      await waitFor(() => expect(preset("Developer").disabled).toBe(false));
      expect(sw("A").disabled).toBe(false);
    });

    it("a preset under Only creates the exception, and leaving Only deletes it", async () => {
      panel(withPresets());
      fireEvent.click(screen.getByRole("radio", { name: /Only payment-service/ }));
      fireEvent.click(preset("Ownership"));
      await waitFor(() => expect(commands.saveSectionChoices).toHaveBeenCalledWith(REF, "entity", { a: false, b: false, c: false }));
      await waitFor(() => expect(preset("Developer").disabled).toBe(false));
      fireEvent.click(screen.getByRole("radio", { name: /All components/ }));
      await waitFor(() => expect(commands.saveSectionChoices).toHaveBeenCalledWith(REF, "entity", {}));
      expect(commands.saveSectionChoices).toHaveBeenCalledTimes(2);
    });

    it("a failed preset save shows the alert", async () => {
      vi.mocked(commands.saveSectionChoices).mockResolvedValue({ status: "error", error: { kind: "io", message: "disk" } } as never);
      panel(withPresets());
      fireEvent.click(preset("Ownership"));
      expect((await screen.findByRole("alert")).textContent).toContain("disk");
      expect(preset("Developer").checked).toBe(true);
    });

    it("arrow keys move between presets without applying them", () => {
      panel(withPresets());
      const dev = preset("Developer");
      dev.focus();
      fireEvent.keyDown(dev, { key: "ArrowDown" });
      expect(document.activeElement).toBe(preset("Ownership"));
      fireEvent.keyDown(preset("Ownership"), { key: "ArrowUp" });
      expect(document.activeElement).toBe(dev);
      expect(commands.saveSectionChoices).not.toHaveBeenCalled();
      expect(dev.checked).toBe(true);
    });

    it("keeps focus on the applied preset after it saves", async () => {
      let resolve!: (v: unknown) => void;
      vi.mocked(commands.saveSectionChoices).mockImplementationOnce(() => new Promise((r) => (resolve = r)) as never);
      panel(withPresets());
      const own = preset("Ownership");
      own.focus();
      fireEvent.click(own);
      // A browser drops focus from a control that becomes disabled; jsdom doesn't, so pretend.
      await waitFor(() => expect(own.disabled).toBe(true));
      const active = vi.spyOn(document, "activeElement", "get").mockReturnValue(document.body);
      const refocus = vi.spyOn(own, "focus");
      resolve(ok(null));
      await waitFor(() => expect(own.disabled).toBe(false));
      expect(refocus).toHaveBeenCalled();
      active.mockRestore();
    });

    it("presetOf matches regardless of order", () => {
      const v = withPresets({ sections: [section("c", { enabled: true }), section("a", { enabled: true })] });
      expect(presetOf(v)).toBe("dev");
      expect(presetOf(view({ presets: [] }))).toBeNull();
    });
  });

  it("formats capabilities", () => {
    expect(needsLine({ hosts: ["https://gitlab.com", "http://x.test:8080"], executables: ["kubectl"], paths: ["docs/a.md"] })).toBe(
      "calls gitlab.com · calls x.test:8080 · runs kubectl · reads docs/a.md",
    );
    expect(needsLine({})).toBe("");
  });
});
