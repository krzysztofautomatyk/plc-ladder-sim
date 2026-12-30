import { describe, expect, it } from "vitest";
import { when } from "./history";

describe("when a project was opened", () => {
  const now = new Date(2026, 11, 30, 22, 0);
  it("is told as one would say it", () => {
    expect(when(new Date(2026, 11, 30, 9, 5).toISOString(), now)).toMatch(/^dzisiaj 0?9:05/);
    expect(when(new Date(2026, 11, 29, 23, 59).toISOString(), now)).toMatch(/^wczoraj /);
    expect(when(new Date(2026, 11, 1, 9, 5).toISOString(), now)).toMatch(/2026/);
    expect([when("", now), when("x", now)]).toEqual(["", ""]);
  });
});
