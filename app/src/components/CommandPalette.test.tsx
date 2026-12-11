import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { describe, expect, it, vi } from "vitest";
import type { PaletteItem } from "../palette";
import { CommandPalette } from "./CommandPalette";

const ent = (ref: string, mine = false): PaletteItem => ({
  type: "entity",
  ref,
  kind: ref.slice(0, ref.indexOf(":")),
  name: ref.slice(ref.lastIndexOf("/") + 1),
  title: null,
  mine,
});
const items: PaletteItem[] = [
  ent("component:default/payment-service", true),
  ent("component:default/payment-gateway"),
  ent("system:default/payments"),
  { type: "dashboard", id: "home", label: "Home" },
  { type: "action", id: "settings", label: "Settings" },
  { type: "action", id: "theme-dark", label: "Theme: Dark" },
];

function setup(over: Partial<{ items: PaletteItem[]; recent: string[] }> = {}) {
  const onPick = vi.fn();
  const onClose = vi.fn();
  const [list, setList] = createSignal(over.items ?? items);
  render(() => (
    <CommandPalette open={true} onClose={onClose} items={list()} recent={over.recent ?? []} onPick={onPick} />
  ));
  const input = screen.getByRole("combobox");
  const rows = () => screen.queryAllByRole("option");
  const active = () => rows().find((r) => r.getAttribute("aria-selected") === "true");
  return { onPick, onClose, input, rows, active, setList };
}

describe("CommandPalette", () => {
  it("opens focused on an empty search showing recents then actions", () => {
    const { input, rows } = setup({
      recent: ["component:default/payment-gateway"],
    });
    expect(document.activeElement).toBe(input);
    expect((input as HTMLInputElement).value).toBe("");
    expect(screen.getByRole("dialog", { name: "Command palette" })).toBeTruthy();
    expect(rows().map((r) => r.textContent)).toEqual([
      expect.stringContaining("payment-gateway"),
      expect.stringContaining("Settings"),
      expect.stringContaining("Theme: Dark"),
    ]);
    expect(rows()[0].textContent).toContain("recent");
  });

  it("ranks typed rows with kind and yours markers", () => {
    const { input, rows } = setup();
    fireEvent.input(input, { target: { value: "pay" } });
    expect(rows()).toHaveLength(3);
    expect(rows()[0].textContent).toContain("payment-service");
    expect(rows()[0].textContent).toContain("Component");
    expect(rows()[0].textContent).toContain("yours");
    expect(rows()[2].textContent).toContain("System");
  });

  it("moves the active row with the arrows, wrapping, and picks it with Enter", () => {
    const { input, active, onPick, onClose } = setup();
    fireEvent.input(input, { target: { value: "pay" } });
    expect(active()?.textContent).toContain("payment-service");
    expect(input.getAttribute("aria-activedescendant")).toBe(active()?.id);
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(active()?.textContent).toContain("payment-gateway");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(active()?.textContent).toContain("payments");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith(items[0]);
    expect(onClose).toHaveBeenCalled();
  });

  it("picks a clicked row", () => {
    const { input, rows, onPick } = setup();
    fireEvent.input(input, { target: { value: "pay" } });
    fireEvent.click(rows()[1]);
    expect(onPick).toHaveBeenCalledWith(items[1]);
  });

  it("closes on Escape", () => {
    const { onClose } = setup();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });

  it("says when nothing matches and ignores Enter", () => {
    const { input, onPick } = setup();
    fireEvent.input(input, { target: { value: "zzzz" } });
    expect(screen.getByText("No matches")).toBeTruthy();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).not.toHaveBeenCalled();
  });

  it("keeps the active row in range when the items shrink", () => {
    const { input, active, onPick, setList } = setup();
    fireEvent.input(input, { target: { value: "pay" } });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    setList([items[0]]);
    expect(active()?.textContent).toContain("payment-service");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith(items[0]);
  });
});
