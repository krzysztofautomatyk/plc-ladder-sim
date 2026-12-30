import { expect, it } from "vitest";
import library from "./library.json";

/** Numbers that each command of a path takes at once. */
const TAKES: Record<string, number> = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };
const NUMBER = /^[\s,]*([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)/i;

/** Where a path cannot be read, as a browser would tell. */
function broken(d: string): string {
  for (const [, letter, rest] of d.matchAll(/([a-df-z])([^a-df-z]*)/gi)) {
    const takes = TAKES[letter!.toLowerCase()];
    if (takes === undefined) return `unknown command ${letter}`;
    let [left, count] = [rest!, 0];
    while (left.trim()) {
      // The two flags of an arc need nothing behind them.
      const flag = takes === 7 && (count % 7 === 3 || count % 7 === 4);
      const found = flag ? /^[\s,]*([01])/.exec(left) : NUMBER.exec(left);
      if (!found) return `${letter}${rest!.slice(0, 40)}`;
      left = left.slice(found[0].length);
      count += 1;
    }
    if (takes ? count === 0 || count % takes : count) return `${letter} with ${count} numbers: ${rest!.slice(0, 60)}`;
  }
  return "";
}

it("finds a number that is missing", () => {
  expect(broken("M0 0c1 2 3 4 5 6a1 1 0 011 1z")).toBe("");
  expect(broken("M0 0c-3.7 1.7-80-9.7-3.7")).toContain("5 numbers");
});

it("every drawing of the library can be drawn whole", () => {
  const wrong = JSON.stringify(library).matchAll(/ d=\\"([^"\\]*)\\"/g);
  const all = [...wrong].map(([, d]) => d!);
  expect(all.length).toBeGreaterThan(50);
  expect(all.map(broken).filter(Boolean)).toEqual([]);
});
