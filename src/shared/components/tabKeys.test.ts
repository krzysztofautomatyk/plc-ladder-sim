import { describe, expect, it } from "vitest";
import { tabTarget } from "./tabKeys";

describe("keys of a row of tabs", () => {
  it("goes around both ends", () => {
    expect(tabTarget("ArrowRight", 0, 3)).toBe(1);
    expect(tabTarget("ArrowRight", 2, 3)).toBe(0);
    expect(tabTarget("ArrowLeft", 0, 3)).toBe(2);
  });
  it("jumps to the first and the last", () => {
    expect(tabTarget("Home", 2, 3)).toBe(0);
    expect(tabTarget("End", 0, 3)).toBe(2);
  });
  it("leaves other keys and an empty row alone", () => {
    expect(tabTarget("Enter", 0, 3)).toBeNull();
    expect(tabTarget("ArrowRight", 0, 0)).toBeNull();
  });
});
