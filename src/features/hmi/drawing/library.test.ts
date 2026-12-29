/** The built-in symbols: every rule finds its layer and its place, and nothing is there that is not allowed. */
import { describe, expect, it } from "vitest";
import { colorOf, LIBRARY } from "../hmi";
import { groupedSymbols, groupOf, OWN } from "./libraryGroups";
import allowed from "../svgAllowed.json";

describe("the library of symbols", () => {
  it.each(LIBRARY.map((s) => [s.id, s] as const))("%s is complete", (_, s) => {
    expect(s.name).toBeTruthy();
    expect(groupOf(s.id)).not.toBe(OWN());
    const ids = [...s.svg.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
    expect(new Set(ids).size).toBe(ids.length);
    const asked = new Set<string>();
    for (const r of s.rules ?? []) {
      expect(ids).toContain(r.layer);
      for (const [, p] of r.when.matchAll(/\{([^{}]+)\}/g)) asked.add(p!);
      for (const c of [r.fill, r.stroke]) if (c) expect(colorOf(c)).toBe(c);
    }
    expect([...asked].sort()).toEqual([...(s.params ?? [])].sort());
    for (const [, tag] of s.svg.matchAll(/<([a-zA-Z]+)/g)) expect(allowed.elements).toContain(tag);
    for (const [, name] of s.svg.matchAll(/ ([a-zA-Z-]+)="/g)) expect(allowed.attributes).toContain(name);
  });

  it("does not say in green that something is safe", () => {
    const green = LIBRARY.filter((s) => ["curtain", "rope", "estop", "ix_lock", "ix_drive_safety"].includes(s.id)).filter((s) => JSON.stringify(s.rules).includes("#22a45d"));
    expect(green).toEqual([]);
  });

  it("is found by its name and by its group", () => {
    const titles = (search: string) => groupedSymbols(LIBRARY, search).map((g) => [g.title, g.symbols.length]);
    expect(titles("kurtyna")).toEqual([["Osłony i zatrzymanie", 1]]);
    expect(titles("czujniki")).toEqual([["Czujniki", 5]]);
    expect(titles("nic takiego")).toEqual([]);
    expect(groupedSymbols([...LIBRARY, { id: "moj", w: 1, h: 1, svg: "" }])[0]?.title).toBe(OWN());
    expect(groupedSymbols(LIBRARY).reduce((n, g) => n + g.symbols.length, 0)).toBe(LIBRARY.length);
  });
});
