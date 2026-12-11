import { render } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";
import { BrandIcon } from "./BrandIcon";

describe("BrandIcon", () => {
  it("renders the Daylight and Night Beam images, both decorative", () => {
    const { container } = render(() => <BrandIcon class="extra" />);
    const icon = container.querySelector(".brand-icon")!;
    expect(icon.classList.contains("extra")).toBe(true);
    expect(icon.getAttribute("aria-hidden")).toBe("true");
    const day = icon.querySelector("img.brand-day")!;
    const night = icon.querySelector("img.brand-night")!;
    expect(day.getAttribute("alt")).toBe("");
    expect(night.getAttribute("alt")).toBe("");
    expect(day.getAttribute("src")).toMatch(/brand-day/);
    expect(night.getAttribute("src")).toMatch(/brand-night/);
    // Images, not inline SVG: two inline copies would share gradient ids (WebKit draws nothing).
    expect(icon.querySelector("svg")).toBeNull();
  });
});
