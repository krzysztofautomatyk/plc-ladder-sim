import { describe, expect, it } from "vitest";
import { fitting, NARROWEST, navLayout } from "./navLayout.svelte";

describe("the width of the navigator", () => {
  it("stays between a readable tree and a visible editor", () => {
    expect(fitting(20, 1400)).toBe(NARROWEST);
    expect(fitting(600, 1400)).toBe(600);
    expect(fitting(5000, 1400)).toBe(1160);
    expect(fitting(500, 300)).toBe(NARROWEST);
  });
  it("goes to the widest and back", () => {
    navLayout.toggleWide(1400);
    expect(navLayout.width).toBe(1160);
    navLayout.toggleWide(1400);
    expect(navLayout.width).toBe(0);
  });
});
