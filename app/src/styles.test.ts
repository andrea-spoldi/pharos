import { describe, expect, it } from "vitest";
import css from "./styles.css?raw";

/** The type scale (T-046, DESIGN.md Hierarchy): every size in the app is one of these steps. */
const SCALE: Record<string, string> = {
  "--fs-caption": "0.75rem",
  "--fs-small": "0.85rem",
  "--fs-body-sm": "0.9rem",
  "--fs-body": "1rem",
  "--fs-title": "1.15rem",
  "--fs-page": "1.35rem",
  "--fs-headline": "1.5rem",
};

/** The declarations of every rule whose selector matches exactly. */
const rules = (selector: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter((m) => m[1].trim() === selector).map((m) => m[2]);

describe("styles", () => {
  it("defines the type scale once, on :root", () => {
    const root = rules(":root")[0];
    for (const [token, value] of Object.entries(SCALE)) expect(root).toContain(`${token}: ${value};`);
  });

  it("sets every font size from the scale", () => {
    const sizes = [...css.matchAll(/font-size:\s*([^;]+);/g)].map((m) => m[1].trim());
    const off = sizes.filter((s) => !/^var\(--fs-[a-z-]+\)$/.test(s) || !(s.slice(4, -1) in SCALE));
    expect(off).toEqual([]);
  });

  it("keeps unavailable sections' text at full contrast", () => {
    const dimmed = [".sec.unavailable .t", ".sec.unavailable .d", ".sec.unavailable .t,\n.sec.unavailable .d"]
      .flatMap(rules)
      .filter((body) => /opacity/.test(body));
    expect(dimmed).toEqual([]);
  });
});
