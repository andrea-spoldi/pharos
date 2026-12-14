import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";
import { commands, type DashboardView } from "../bindings";
import { NarrowBar } from "./NarrowBar";

vi.mock("../bindings", () => ({ commands: { createDashboard: vi.fn() } }));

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

const list = [view("p:home", "Home"), view("p:ops", "Ops"), view("u:1", "My work")];
const base = { dashboards: list, onCreated: () => {}, title: "ACME", status: null, syncing: false, onSettings: () => {}, onOpen: () => {} };
const trigger = () => screen.getByRole("button", { name: /Home/ });

const catalog = [
  { kind: "component", label: "Components", mono: "C", count: 3 },
  { kind: "api", label: "APIs", mono: "A", count: 2 },
];

describe("NarrowBar", () => {
  it("lists catalog kinds in the menu", () => {
    const onCatalog = vi.fn();
    render(() => <NarrowBar {...base} catalog={catalog} catalogCurrent="api" onCatalog={onCatalog} />);
    const button = screen.getByRole("button", { name: /APIs/ });
    fireEvent.click(button);
    expect(screen.getByRole("heading", { name: "Catalog" })).toBeTruthy();
    const menu = within(document.querySelector(".menu") as HTMLElement);
    expect(menu.getByRole("button", { name: "APIs" }).getAttribute("aria-current")).toBe("page");
    fireEvent.click(menu.getByRole("button", { name: "Components" }));
    expect(onCatalog).toHaveBeenCalledWith("component");
  });

  it("leads the trigger with the theme-aware logo", () => {
    render(() => <NarrowBar {...base} current="p:home" />);
    expect(trigger().querySelectorAll(".brand-icon img")).toHaveLength(2);
  });

  it("menu_lists_home_dashboards_then_catalog", () => {
    render(() => <NarrowBar {...base} current="p:home" onSync={() => {}} catalog={catalog} onCatalog={() => {}} />);
    const button = trigger();
    expect(button.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(button);
    expect(button.getAttribute("aria-expanded")).toBe("true");
    const el = document.querySelector(".menu") as HTMLElement;
    expect(Array.from(el.querySelectorAll("h2")).map((h) => h.textContent)).toEqual(["Dashboards", "Catalog"]);
    expect(screen.queryByRole("heading", { name: "Platform" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Mine" })).toBeNull();
    const menu = within(el);
    const names = menu.getAllByRole("button").map((b) => b.querySelector(".nav-label")?.textContent ?? b.textContent);
    expect(names).toEqual(["Home", "Ops", "My work", "New dashboard", "Components", "APIs", "Sync now", "Settings"]);
    expect(menu.getByRole("button", { name: "Home" }).getAttribute("aria-current")).toBe("page");
    expect(menu.getByRole("button", { name: "Home" }).querySelector(".nav-mono svg")).toBeTruthy();
    const mine = menu.getByRole("button", { name: "My work (your dashboard)" });
    expect(mine.querySelector(".nav-mono.mine")).toBeTruthy();
    expect(menu.getByRole("button", { name: "Ops" }).querySelector(".nav-mono.mine")).toBeNull();
  });

  it("trigger_is_a_disclosure_not_a_menu_popup", () => {
    render(() => <NarrowBar {...base} current="p:home" />);
    expect(trigger().getAttribute("aria-haspopup")).toBeNull();
    expect(trigger().getAttribute("aria-expanded")).toBe("false");
  });

  it("new_dashboard_is_offered_in_dashboards_even_when_empty", () => {
    render(() => <NarrowBar {...base} dashboards={[]} />);
    fireEvent.click(screen.getByRole("button", { name: /ACME/ }));
    expect(screen.getByRole("heading", { name: "Dashboards" })).toBeTruthy();
    const item = screen.getByRole("button", { name: /New dashboard/ });
    expect(item.className).toContain("menu-item");
    fireEvent.click(item);
    expect(screen.getByRole("dialog", { name: "New dashboard" })).toBeTruthy();
  });

  it("menu_closes_on_escape_and_selection", () => {
    const onOpen = vi.fn();
    render(() => <NarrowBar {...base} current="p:home" onOpen={onOpen} />);
    const button = trigger();
    fireEvent.click(button);
    fireEvent.keyDown(screen.getByRole("button", { name: "Ops" }), { key: "Escape" });
    expect(document.querySelector(".menu")).toBeNull();
    expect(document.activeElement).toBe(button);

    fireEvent.click(button);
    fireEvent.click(screen.getByRole("button", { name: "Ops" }));
    expect(onOpen).toHaveBeenCalledWith("p:ops");
    expect(document.querySelector(".menu")).toBeNull();
    expect(document.activeElement).toBe(button);
  });

  it("falls_back_to_the_platform_title", () => {
    render(() => <NarrowBar {...base} dashboards={[]} />);
    expect(screen.getByRole("button", { name: /ACME/ })).toBeTruthy();
  });

  it("creating_returns_focus_to_the_trigger", async () => {
    const created = view("u:2", "Fresh");
    vi.mocked(commands.createDashboard).mockResolvedValue({ status: "ok", data: created });
    const onCreated = vi.fn();
    render(() => <NarrowBar {...base} current="p:home" onCreated={onCreated} />);
    const button = trigger();
    fireEvent.click(button);
    fireEvent.click(screen.getByRole("button", { name: /New dashboard/ }));
    const dialog = within(screen.getByRole("dialog"));
    fireEvent.input(dialog.getByLabelText("Title"), { target: { value: "Fresh" } });
    fireEvent.click(dialog.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(created));
    expect(document.querySelector(".menu")).toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(button));
  });

  it("menu_closes_when_focus_tabs_out", () => {
    render(() => <NarrowBar {...base} current="p:home" />);
    const outside = document.createElement("button");
    document.body.append(outside);
    fireEvent.click(trigger());
    const settings = screen.getByRole("button", { name: "Settings" });
    fireEvent.focusOut(settings, { relatedTarget: outside });
    expect(document.querySelector(".menu")).toBeNull();
    outside.remove();
  });

  it("focus_moving_within_the_menu_keeps_it_open", () => {
    render(() => <NarrowBar {...base} current="p:home" />);
    fireEvent.click(trigger());
    fireEvent.focusOut(screen.getByRole("button", { name: "Ops" }), {
      relatedTarget: screen.getByRole("button", { name: "Settings" }),
    });
    expect(document.querySelector(".menu")).not.toBeNull();
  });

  it("mousedown_in_the_new_dashboard_dialog_keeps_the_menu_open", () => {
    render(() => <NarrowBar {...base} current="p:home" />);
    fireEvent.click(trigger());
    fireEvent.click(screen.getByRole("button", { name: /New dashboard/ }));
    fireEvent.mouseDown(screen.getByRole("dialog"));
    expect(document.querySelector(".menu")).not.toBeNull();
    fireEvent.mouseDown(document.body);
    expect(document.querySelector(".menu")).toBeNull();
  });
});
