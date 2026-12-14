import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type DashboardView } from "../bindings";
import { SIDEBAR_KEY, setSidebarMode, sidebarMode } from "../sidebar";
import { repoName, Sidebar } from "./Sidebar";

vi.mock("../bindings", () => ({ commands: { createDashboard: vi.fn() } }));

const ok = <T,>(data: T) => ({ status: "ok" as const, data });

function view(id: string, title: string): DashboardView {
  const user = id.startsWith("u:");
  return {
    id,
    origin: user ? "user" : "platform",
    editable: user,
    metadata: { name: title.toLowerCase(), title, version: null, description: null },
    placements: [],
  };
}

const chrome = {
  title: "ACME",
  source: {
    id: 1,
    url: "https://github.com/acme/platform.git",
    branch: "main",
    local_path: "",
    synced_commit: "a".repeat(40),
    synced_at: null,
    approved_capability_hash: null,
  },
  status: null,
  syncing: false,
  onSettings: () => {},
  settingsCurrent: false,
};
const list = [view("p:home", "Home"), view("p:ops", "Ops"), view("u:1", "My work")];
const dashNav = () => screen.getByRole("navigation", { name: "Dashboards" });
const labels = (nav: HTMLElement) =>
  within(nav)
    .getAllByRole("button")
    .map((b) => b.querySelector(".nav-label")?.textContent);

const catalog = [
  { kind: "component", label: "Components", mono: "C", count: 3 },
  { kind: "group", label: "Teams", mono: "T", count: 2 },
];

describe("Sidebar", () => {
  it("lists catalog kinds below the dashboards", () => {
    const onCatalog = vi.fn();
    render(() => (
      <Sidebar
        {...chrome}
        dashboards={list}
        onOpen={() => {}}
        onCreated={() => {}}
        catalog={catalog}
        catalogCurrent="component"
        onCatalog={onCatalog}
      />
    ));
    const nav = screen.getByRole("navigation", { name: "Catalog" });
    expect(within(nav).getByRole("heading", { name: "Catalog" })).toBeTruthy();
    expect(labels(nav)).toEqual(["Components", "Teams"]);
    // Home and the dashboards come first; Catalog follows them (T-047).
    expect(dashNav().compareDocumentPosition(nav) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(nav).getByRole("button", { name: "Components" }).getAttribute("aria-current")).toBe("page");
    fireEvent.click(within(nav).getByRole("button", { name: "Teams" }));
    expect(onCatalog).toHaveBeenCalledWith("group");
  });

  it("has no catalog group before the first sync", () => {
    render(() => (
      <Sidebar
        {...chrome}
        dashboards={[]}
        onOpen={() => {}}
        onCreated={() => {}}
        catalog={catalog}
        onCatalog={() => {}}
        neverSynced
      />
    ));
    expect(screen.queryByRole("navigation", { name: "Catalog" })).toBeNull();
  });

  beforeEach(() => {
    vi.mocked(commands.createDashboard).mockReset();
    localStorage.clear();
    setSidebarMode("open");
  });

  it("one_dashboards_group_home_pinned_first", () => {
    render(() => <Sidebar {...chrome} dashboards={list} onOpen={() => {}} onCreated={() => {}} />);
    expect(labels(dashNav())).toEqual(["Home", "Ops", "My work", "New dashboard"]);
    expect(within(dashNav()).getByRole("heading", { name: "Dashboards" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Platform" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Mine" })).toBeNull();
  });

  it("your_dashboard_is_named_and_outlined", () => {
    render(() => <Sidebar {...chrome} dashboards={list} onOpen={() => {}} onCreated={() => {}} />);
    const mine = screen.getByRole("button", { name: "My work (your dashboard)" });
    expect(mine.querySelector(".nav-mono.mine")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Ops" }).querySelector(".nav-mono.mine")).toBeNull();
  });

  it("home_has_a_drawn_glyph", () => {
    render(() => <Sidebar {...chrome} dashboards={list} onOpen={() => {}} onCreated={() => {}} />);
    const tile = screen.getByRole("button", { name: "Home" }).querySelector(".nav-mono")!;
    expect(tile.querySelector("svg")).toBeTruthy();
    expect(tile.textContent).toBe("");
  });

  it("home_stays_first_when_a_user_dashboard_is_landing", () => {
    const landingFirst = [view("u:1", "My work"), view("p:home", "Home"), view("p:ops", "Ops")];
    render(() => (
      <Sidebar {...chrome} dashboards={landingFirst} landing="u:1" onOpen={() => {}} onCreated={() => {}} />
    ));
    expect(labels(dashNav())).toEqual(["Home", "Ops", "My work", "New dashboard"]);
  });

  it("no_home_pins_nothing", () => {
    render(() => (
      <Sidebar
        {...chrome}
        dashboards={[view("p:ops", "Ops"), view("u:1", "My work")]}
        onOpen={() => {}}
        onCreated={() => {}}
      />
    ));
    expect(labels(dashNav())).toEqual(["Ops", "My work", "New dashboard"]);
    expect(screen.queryByRole("button", { name: "Home" })).toBeNull();
  });

  it("pinned_home_keeps_current_and_landing", () => {
    render(() => (
      <Sidebar {...chrome} dashboards={list} current="p:home" landing="p:home" onOpen={() => {}} onCreated={() => {}} />
    ));
    const home = screen.getByRole("button", { name: /Home.*Landing dashboard/ });
    expect(home.getAttribute("aria-current")).toBe("page");
  });

  it("dashboards_group_keeps_new_dashboard_with_only_home", () => {
    render(() => <Sidebar {...chrome} dashboards={[view("p:home", "Home")]} onOpen={() => {}} onCreated={() => {}} />);
    expect(labels(dashNav())).toEqual(["Home", "New dashboard"]);
  });

  it("current_item_has_aria_current", () => {
    const onOpen = vi.fn();
    render(() => <Sidebar {...chrome} dashboards={list} current="p:ops" onOpen={onOpen} onCreated={() => {}} />);
    expect(screen.getByRole("button", { name: "Ops" }).getAttribute("aria-current")).toBe("page");
    expect(screen.getByRole("button", { name: "Home" }).getAttribute("aria-current")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "My work (your dashboard)" }));
    expect(onOpen).toHaveBeenCalledWith("u:1");
  });

  it("landing_cue_in_accessible_name", () => {
    render(() => <Sidebar {...chrome} dashboards={list} landing="p:home" onOpen={() => {}} onCreated={() => {}} />);
    const home = screen.getByRole("button", { name: /Home.*Landing dashboard/ });
    expect(home.querySelector(".landing-mark")?.getAttribute("aria-hidden")).toBe("true");
    expect(screen.getByRole("button", { name: "Ops" })).toBeTruthy();
  });

  it("new_dashboard_is_last_in_dashboards", async () => {
    const created = view("u:2", "Fresh");
    vi.mocked(commands.createDashboard).mockResolvedValue(ok(created));
    const onCreated = vi.fn();
    render(() => <Sidebar {...chrome} dashboards={list} onOpen={() => {}} onCreated={onCreated} />);
    expect(within(dashNav()).getAllByRole("button").at(-1)).toBe(
      within(dashNav()).getByRole("button", { name: "+ New dashboard" }),
    );

    fireEvent.click(within(dashNav()).getByRole("button", { name: "+ New dashboard" }));
    const dialog = within(screen.getByRole("dialog"));
    fireEvent.input(dialog.getByLabelText("Title"), { target: { value: "Fresh" } });
    fireEvent.click(dialog.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(created));
    expect(commands.createDashboard).toHaveBeenCalledWith("Fresh");
  });

  it("derives_owner_repo_with_fallback_to_the_full_url", () => {
    expect(repoName("https://github.com/acme/platform.git")).toBe("acme/platform");
    expect(repoName("git@github.com:acme/platform.git")).toBe("acme/platform");
    expect(repoName("/Users/me/work/platform/")).toBe("work/platform");
    expect(repoName("platform")).toBe("platform");
  });

  it("footer_offers_sync_and_settings", () => {
    const onSync = vi.fn();
    const onSettings = vi.fn();
    render(() => (
      <Sidebar
        {...chrome}
        dashboards={list}
        onOpen={() => {}}
        onCreated={() => {}}
        onSync={onSync}
        onSettings={onSettings}
        settingsCurrent
      />
    ));
    fireEvent.click(screen.getByRole("button", { name: "Sync now" }));
    expect(onSync).toHaveBeenCalled();
    const settings = screen.getByRole("button", { name: "Settings" });
    expect(settings.getAttribute("aria-current")).toBe("page");
    fireEvent.click(settings);
    expect(onSettings).toHaveBeenCalled();
  });

  describe("rail", () => {
    const mount = (extra: Record<string, unknown> = {}) =>
      render(() => (
        <Sidebar {...chrome} dashboards={list} onOpen={() => {}} onCreated={() => {}} onSync={() => {}} {...extra} />
      ));

    it("toggle_sets_aria_expanded_and_persists", () => {
      mount();
      const toggle = screen.getByRole("button", { name: "Collapse sidebar" });
      expect(toggle.getAttribute("aria-expanded")).toBe("true");
      fireEvent.click(toggle);
      const expand = screen.getByRole("button", { name: "Expand sidebar" });
      expect(expand.getAttribute("aria-expanded")).toBe("false");
      expect(localStorage.getItem(SIDEBAR_KEY)).toBe("rail");
    });

    it("rail_labels_reachable_by_accessible_name", () => {
      setSidebarMode("rail");
      mount();
      expect(screen.getByRole("button", { name: "Home" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Sync now" }).textContent).toBe("↻");
      expect(screen.getByRole("button", { name: "+ New dashboard" })).toBeTruthy();
      expect(screen.getByRole("heading", { name: "Dashboards" })).toBeTruthy();
      expect(screen.getByTestId("brand").textContent).toContain("ACME");
      expect(screen.getByTestId("brand").querySelectorAll(".brand-icon img")).toHaveLength(2);
      expect(screen.getByTestId("brand").querySelector(".sr-only")).toBeTruthy();
      expect(screen.getByTestId("source").classList.contains("sr-only")).toBe(true);
    });

    it("rail_keeps_sync_status_region", () => {
      setSidebarMode("rail");
      mount({ status: "Synced" });
      const region = screen.getByRole("status");
      expect(region.textContent).toBe("Synced");
      expect(region.classList.contains("sr-only")).toBe(true);
    });

    it("shortcut_toggles", () => {
      mount();
      fireEvent.keyDown(document.body, { key: "\\", ctrlKey: true });
      expect(sidebarMode()).toBe("rail");
      fireEvent.keyDown(document.body, { key: "\\", metaKey: true });
      expect(sidebarMode()).toBe("open");
      fireEvent.keyDown(document.body, { key: "\\" });
      expect(sidebarMode()).toBe("open");
    });

    it("shortcut_ignored_while_typing_or_in_dialog", () => {
      mount();
      const input = document.createElement("input");
      document.body.append(input);
      input.focus();
      fireEvent.keyDown(input, { key: "\\", ctrlKey: true });
      expect(sidebarMode()).toBe("open");
      input.remove();

      fireEvent.click(screen.getByRole("button", { name: "+ New dashboard" }));
      expect(screen.getByRole("dialog")).toBeTruthy();
      fireEvent.keyDown(document.body, { key: "\\", ctrlKey: true });
      expect(sidebarMode()).toBe("open");
    });

    it("tooltip_on_focus_in_rail", () => {
      setSidebarMode("rail");
      mount();
      expect(screen.queryByRole("tooltip")).toBeNull();
      fireEvent.focusIn(screen.getByRole("button", { name: "Ops" }));
      expect(screen.getByRole("tooltip").textContent).toBe("Ops");
      fireEvent.focusOut(screen.getByRole("button", { name: "Ops" }));
      expect(screen.queryByRole("tooltip")).toBeNull();
      fireEvent.mouseOver(screen.getByRole("button", { name: "Sync now" }));
      expect(screen.getByRole("tooltip").textContent).toBe("Sync now");
    });

    it("rail_tooltip_names_your_dashboard", () => {
      setSidebarMode("rail");
      mount();
      fireEvent.focusIn(screen.getByRole("button", { name: "My work (your dashboard)" }));
      expect(screen.getByRole("tooltip").textContent).toBe("My work · your dashboard");
      fireEvent.focusIn(screen.getByRole("button", { name: "Home" }));
      expect(screen.getByRole("tooltip").textContent).toBe("Home");
    });

    it("tooltip_on_the_collapse_toggle_in_rail", () => {
      setSidebarMode("rail");
      mount();
      fireEvent.focusIn(screen.getByRole("button", { name: "Expand sidebar" }));
      expect(screen.getByRole("tooltip").textContent).toBe("Expand sidebar");
    });

    it("tooltip_is_portalled_to_body", () => {
      setSidebarMode("rail");
      mount();
      fireEvent.focusIn(screen.getByRole("button", { name: "Ops" }));
      expect(screen.getByRole("tooltip").parentElement?.parentElement).toBe(document.body);
    });

    it("new_dashboard_dialog_root_is_a_child_of_body", () => {
      mount();
      fireEvent.click(screen.getByRole("button", { name: "+ New dashboard" }));
      const backdrop = screen.getByRole("dialog").parentElement as HTMLElement;
      // Solid's Portal wraps its content in one div appended to body.
    expect(backdrop.parentElement?.parentElement).toBe(document.body);
      expect(document.querySelector("aside.sidebar")?.contains(backdrop)).toBe(false);
    });

    it("tooltip_clears_when_leaving_rail", () => {
      setSidebarMode("rail");
      mount();
      fireEvent.focusIn(screen.getByRole("button", { name: "Ops" }));
      expect(screen.getByRole("tooltip")).toBeTruthy();
      setSidebarMode("open");
      expect(screen.queryByRole("tooltip")).toBeNull();
    });

    it("open_toggle_has_a_title", () => {
      mount();
      expect(screen.getByRole("button", { name: "Collapse sidebar" }).getAttribute("title")).toBe("Collapse sidebar (⌘\\)");
    });

    it("syncing_in_rail_keeps_its_tooltip_and_ignores_clicks", () => {
      setSidebarMode("rail");
      const onSync = vi.fn();
      mount({ syncing: true, onSync });
      const icon = screen.getByRole("button", { name: "Syncing…" }) as HTMLButtonElement;
      // aria-disabled, not disabled: a disabled button gets no mouse events, so no tooltip.
      expect(icon.disabled).toBe(false);
      expect(icon.getAttribute("aria-disabled")).toBe("true");
      fireEvent.mouseOver(icon);
      expect(screen.getByRole("tooltip").textContent).toBe("Syncing…");
      fireEvent.click(icon);
      expect(onSync).not.toHaveBeenCalled();
    });

    it("tooltip_clears_on_mouse_leave", () => {
      setSidebarMode("rail");
      mount();
      fireEvent.mouseOver(screen.getByRole("button", { name: "Ops" }));
      expect(screen.getByRole("tooltip")).toBeTruthy();
      fireEvent.mouseLeave(document.querySelector("aside.sidebar") as HTMLElement);
      expect(screen.queryByRole("tooltip")).toBeNull();
    });

    it("tooltip_clears_when_the_rail_scrolls", () => {
      setSidebarMode("rail");
      mount();
      fireEvent.mouseOver(screen.getByRole("button", { name: "Ops" }));
      expect(screen.getByRole("tooltip")).toBeTruthy();
      fireEvent.scroll(document.querySelector("aside.sidebar") as HTMLElement);
      expect(screen.queryByRole("tooltip")).toBeNull();
    });

    describe("catalog", () => {
      const railCatalog = (extra: Record<string, unknown> = {}) => {
        setSidebarMode("rail");
        const onCatalog = vi.fn();
        mount({ catalog, onCatalog, ...extra });
        return onCatalog;
      };
      const entry = () => within(screen.getByRole("navigation", { name: "Catalog" })).getByRole("button", { name: "Catalog" });

      it("rail_collapses_the_catalog_to_one_entry", () => {
        railCatalog();
        const nav = screen.getByRole("navigation", { name: "Catalog" });
        expect(within(nav).getAllByRole("button")).toHaveLength(1);
        expect(entry().getAttribute("aria-expanded")).toBe("false");
        expect(screen.queryByRole("button", { name: "Components" })).toBeNull();
        // An icon, not a letter tile that could match a dashboard's monogram.
        expect(entry().querySelector(".nav-mono svg")).toBeTruthy();
      });

      it("rail_catalog_opens_the_kind_list_and_picks_a_kind", () => {
        const onCatalog = railCatalog();
        fireEvent.click(entry());
        expect(entry().getAttribute("aria-expanded")).toBe("true");
        const list = screen.getByRole("group", { name: "Catalog" });
        expect(within(list).getAllByRole("button").map((b) => b.textContent)).toEqual(["Components", "Teams"]);
        expect(screen.queryByRole("tooltip")).toBeNull();
        fireEvent.click(within(list).getByRole("button", { name: "Teams" }));
        expect(onCatalog).toHaveBeenCalledWith("group");
        expect(screen.queryByRole("group", { name: "Catalog" })).toBeNull();
        expect(document.activeElement).toBe(entry());
      });

      it("rail_catalog_marks_the_current_kind", () => {
        railCatalog({ catalogCurrent: "group" });
        expect(entry().getAttribute("aria-current")).toBe("page");
        fireEvent.click(entry());
        const list = screen.getByRole("group", { name: "Catalog" });
        expect(within(list).getByRole("button", { name: "Teams" }).getAttribute("aria-current")).toBe("page");
        expect(within(list).getByRole("button", { name: "Components" }).getAttribute("aria-current")).toBeNull();
      });

      it("rail_catalog_closes_on_escape_and_outside_click", () => {
        railCatalog();
        fireEvent.click(entry());
        fireEvent.keyDown(within(screen.getByRole("group", { name: "Catalog" })).getByRole("button", { name: "Teams" }), {
          key: "Escape",
        });
        expect(screen.queryByRole("group", { name: "Catalog" })).toBeNull();
        expect(document.activeElement).toBe(entry());
        fireEvent.click(entry());
        fireEvent.mouseDown(document.body);
        expect(screen.queryByRole("group", { name: "Catalog" })).toBeNull();
      });

      it("rail_catalog_closes_when_the_sidebar_opens", () => {
        railCatalog();
        fireEvent.click(entry());
        setSidebarMode("open");
        expect(screen.queryByRole("group", { name: "Catalog" })).toBeNull();
        expect(within(screen.getByRole("navigation", { name: "Catalog" })).getAllByRole("button")).toHaveLength(2);
      });
    });

    it("no_tooltip_when_open", () => {
      mount();
      fireEvent.focusIn(screen.getByRole("button", { name: "Ops" }));
      expect(screen.queryByRole("tooltip")).toBeNull();
    });
  });
});
