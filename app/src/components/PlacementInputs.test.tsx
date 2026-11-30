import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type InputDef } from "../bindings";
import { PlacementInputs } from "./PlacementInputs";

vi.mock("../bindings", () => ({ commands: { setPlacementInputs: vi.fn() } }));

const defs: Record<string, InputDef> = {
  namespace: { type: "string", required: true, label: "Namespace" },
  tier: { type: "enum", values: ["gold", "silver"], label: "Tier" },
};

const setup = (over: Partial<Parameters<typeof PlacementInputs>[0]> = {}) => {
  const onSaved = vi.fn();
  render(() => (
    <PlacementInputs dashboardId="u:1" placementId={5} defs={defs} typed={{}} copied={{}} missing={["namespace"]} onSaved={onSaved} {...over} />
  ));
  return onSaved;
};

describe("PlacementInputs", () => {
  beforeEach(() => {
    vi.mocked(commands.setPlacementInputs).mockReset().mockResolvedValue({ status: "ok", data: {} as never });
  });

  it("shows_fields_for_missing_inputs_and_saves_changed_only", async () => {
    const onSaved = setup({ typed: { tier: "gold" }, missing: ["namespace"] });
    const labels = screen.getAllByText(/Namespace|Tier/).map((e) => e.textContent);
    expect(labels[0]).toContain("Namespace");
    fireEvent.input(screen.getByLabelText(/Namespace/), { target: { value: " payments " } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(commands.setPlacementInputs).toHaveBeenCalledWith("u:1", 5, { namespace: "payments" });
  });

  it("clearing_a_typed_value_sends_null", async () => {
    setup({ typed: { namespace: "a" }, missing: [] });
    fireEvent.input(screen.getByLabelText(/Namespace/), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(commands.setPlacementInputs).toHaveBeenCalledWith("u:1", 5, { namespace: null }));
  });

  it("copied_template_is_read_only_until_replace", async () => {
    setup({ copied: { namespace: "{{ user.team }}" }, missing: [] });
    expect(screen.getByText("{{ user.team }}")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Save" }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Replace Namespace" }));
    fireEvent.input(screen.getByLabelText(/Namespace/), { target: { value: "ops" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(commands.setPlacementInputs).toHaveBeenCalledWith("u:1", 5, { namespace: "ops" }));
  });

  it("save_error_is_shown", async () => {
    vi.mocked(commands.setPlacementInputs).mockResolvedValue({
      status: "error",
      error: { kind: "invalidValue", message: "namespace: no templates" } as never,
    });
    const onSaved = setup();
    fireEvent.input(screen.getByLabelText(/Namespace/), { target: { value: "x" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect((await screen.findByRole("alert")).textContent).toContain("namespace: no templates");
    expect(onSaved).not.toHaveBeenCalled();
  });
});
