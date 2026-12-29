import { expect, it } from "vitest";
// @ts-expect-error a plain script without types
import { problems } from "./check-structure.mjs";

it("keeps files small, imports in one direction and the documentation true", () => {
  expect(problems()).toEqual([]);
});
