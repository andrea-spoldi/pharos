import { describe, expect, it } from "vitest";
import { rowFill } from "./entitySections";

describe("rowFill", () => {
  it.each([
    [[], []],
    [[12], [12]],
    [[7, 5, 12], [7, 5, 12]],
    [[7, 12, 5], [12, 12, 12]],
    [[6, 6, 6], [6, 6, 12]],
    [[4, 4, 4, 4], [4, 4, 4, 12]],
    [[8, 8], [12, 12]],
    [[3, 4], [3, 9]],
    [[0, 20], [12, 12]],
  ])("%j fills to %j", (widths, spans) => {
    expect(rowFill(widths)).toEqual(spans);
  });
});
