import type { PlcSymbol } from "../types";

/**
 * The table with the new tags in it. A new tag takes the place of the one at its
 * address and of one with its name; the others stay.
 */
export function mergeTags(table: PlcSymbol[], added: PlcSymbol[]): PlcSymbol[] {
  const place = (t: PlcSymbol) => `${t.area}:${t.index}`;
  const places = new Set(added.map(place));
  const names = new Set(added.map((t) => t.name));
  const kept = table.filter((t) => !places.has(place(t)) && !names.has(t.name));
  const ids = new Set(kept.map((t) => t.id));
  // Ids of a proposal repeat when a client proposes tags twice.
  const fresh = added.map((t) => {
    let id = t.id;
    for (let n = 2; ids.has(id); n++) id = `${t.id}_${n}`;
    ids.add(id);
    return { ...t, id };
  });
  return [...kept, ...fresh];
}
