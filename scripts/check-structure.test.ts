import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";
// @ts-expect-error a plain script without types
import { pathOf, problems } from "./check-structure.mjs";

it("keeps files small, imports in one direction and the documentation true", () => {
  expect(problems()).toEqual([]);
});

it("also looks when it is started as a program, on every system", () => {
  const said = execFileSync(process.execPath, ["scripts/check-structure.mjs"], { encoding: "utf8" });
  expect(said).toContain("The structure is in order.");
});

it("knows which path an area belongs to", () => {
  expect(["ladder", "step7", "mirror", "export"].map(pathOf)).toEqual(["ladder", "step7", "step7", undefined]);
});
