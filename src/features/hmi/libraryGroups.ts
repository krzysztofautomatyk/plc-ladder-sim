/** The built-in symbols by what they are for. Where they come from: `src/assets/licenses`. */
import type { HmiSymbol } from "./types";

const GROUPS: [title: string, ids: string[]][] = [
  ["Napędy i transport", ["motor", "pump", "belt", "roller", "chain", "powerfree", "curve", "switch", "turntable", "transfer", "lifttable", "lift", "carrier", "hanger", "pallet", "stop", "separator", "buffer"]],
  ["Maszyny", ["robot", "gripper", "clamp", "press", "screwer", "cylinder", "valve", "fan", "heater", "tank"]],
  ["Czujniki", ["sensor", "inductive", "beam", "limit", "scanner"]],
  ["Obsługa i sygnalizacja", ["button", "selector", "lamp", "alarm", "tower", "horn", "cabinet", "box"]],
  ["Osłony i zatrzymanie", ["estop", "gate", "curtain", "rope"]],
];
export const OWN = "Z tego projektu";
export const ICONS = "Ikony";
export const SIGNS = "Znaki ISO 7010";
const of = new Map(GROUPS.flatMap(([title, ids]) => ids.map((id): [string, string] => [id, title])));

export const groupOf = (id: string): string => of.get(id) ?? (id.startsWith("ix_") ? ICONS : id.startsWith("iso_") ? SIGNS : OWN);

/** Symbols that fit the search, by group; the ones of the project come first. */
export function groupedSymbols(all: Iterable<HmiSymbol>, search = ""): { title: string; symbols: HmiSymbol[] }[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const found = [...all].filter((s) => {
    const text = `${s.name ?? ""} ${s.id} ${groupOf(s.id)}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
  return [OWN, ...GROUPS.map(([title]) => title), ICONS, SIGNS]
    .map((title) => ({ title, symbols: found.filter((s) => groupOf(s.id) === title) }))
    .filter((g) => g.symbols.length);
}
