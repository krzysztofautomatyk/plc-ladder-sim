import { expect, it } from "vitest";
// @ts-expect-error a plain script without types
import { pathOf, problems } from "./check-structure.mjs";

it("keeps files small, imports in one direction and the documentation true", () => {
  expect(problems()).toEqual([]);
});

it("knows which path an area belongs to", () => {
  expect(["ladder", "step7", "mirror", "export"].map(pathOf)).toEqual(["ladder", "step7", "step7", undefined]);
});
