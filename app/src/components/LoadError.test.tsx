import { fireEvent, render, screen } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";
import { LoadError } from "./LoadError";

const failure = { kind: "internal", message: "database is locked" };

describe("LoadError", () => {
  it("says what failed in a plain sentence and names the next step", () => {
    render(() => <LoadError title="Could not read the catalog." error={failure} />);
    const alert = screen.getByRole("alert");
    expect(alert.querySelector("strong")!.textContent).toBe("Could not read the catalog.");
    expect(alert.textContent).toContain("Sync now to read the platform repo again");
  });

  it("folds the raw error into collapsed details", () => {
    render(() => <LoadError title="Could not read the catalog." error={failure} />);
    const details = screen.getByRole("alert").querySelector("details")!;
    expect(details.open).toBe(false);
    expect(details.querySelector("summary")!.textContent).toBe("Details");
    expect(details.querySelector("pre")!.textContent).toBe("database is locked");
  });

  it("offers Sync now and Open Settings", () => {
    const onSync = vi.fn();
    const onSettings = vi.fn();
    render(() => <LoadError title="Could not read the catalog." error={failure} recovery={{ onSync, onSettings }} />);
    fireEvent.click(screen.getByRole("button", { name: "Sync now" }));
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(onSync).toHaveBeenCalledTimes(1);
    expect(onSettings).toHaveBeenCalledTimes(1);
  });

  it("disables Sync now while a sync runs", () => {
    render(() => (
      <LoadError title="x" error={failure} recovery={{ onSync: () => {}, syncing: true, onSettings: () => {} }} />
    ));
    expect((screen.getByRole("button", { name: "Syncing…" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("offers only Settings while Sync now is not available", () => {
    render(() => <LoadError title="x" error={failure} recovery={{ onSettings: () => {} }} />);
    expect(screen.queryByRole("button", { name: "Sync now" })).toBeNull();
    expect(screen.getByRole("button", { name: "Open Settings" })).toBeTruthy();
  });
});
