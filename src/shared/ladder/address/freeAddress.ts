/** The first address of an area that neither the program nor the tags use. */
import type { MemArea, MemoryConfig, PlcProgramUnit, PlcSymbol } from "../../types";
import { formatAddress, isSiemens } from "./addressFormat";
import { QW_BASE } from "./siemensAddress";
import { collectProgramUsage } from "./addressUsage";

export type FreePrefix = "I" | "Q" | "M" | "R" | "MR";

const AREAS: Record<FreePrefix, { area: MemArea; size: keyof MemoryConfig }> = {
  I: { area: "discrete", size: "inputs" },
  Q: { area: "coil", size: "outputs" },
  M: { area: "memory_bit", size: "markers" },
  R: { area: "holding", size: "data16" },
  MR: { area: "memory_word", size: "internal16" },
};

/** What a person types for each area in a project for Siemens. */
const SIEMENS_PREFIXES: Record<string, FreePrefix> = { I: "I", Q: "Q", M: "M", MW: "MR", DB1: "R", "DB1.DBW": "R" };

export const BIT_PREFIXES: FreePrefix[] = ["I", "Q", "M"];

/** Indexes taken in each area, by the programs and by the tags. */
export type TakenIndexes = Record<MemArea, Set<number>>;

export function takenIndexes(programs: PlcProgramUnit[], symbols: PlcSymbol[]): TakenIndexes {
  const { byArea } = collectProgramUsage(programs);
  const taken = Object.fromEntries(
    Object.entries(byArea).map(([area, indexes]) => [area, new Set(indexes)]),
  ) as TakenIndexes;
  for (const s of symbols) taken[s.area].add(s.index);
  if (isSiemens()) shareBytes(taken);
  return taken;
}

/** In a PLC of Siemens %M10.0 is a part of %MW10, so one takes the other. */
function shareBytes(taken: TakenIndexes) {
  const pairs = [
    ["memory_bit", "memory_word", 0],
    ["coil", "memory_word", QW_BASE],
    ["discrete", "input_reg", 0],
  ] as const;
  for (const [bits, words, base] of pairs) {
    const usedBits = [...taken[bits]];
    for (const word of taken[words]) {
      const first = (word - base) * 16;
      // Words of the other areas, and those behind the last bit.
      if (first < 0 || first >= 4096) continue;
      for (let i = 0; i < 16; i++) taken[bits].add(first + i);
    }
    for (const bit of usedBits) taken[words].add(base + Math.floor(bit / 16));
  }
}

/** `double` asks for two free registers in a row and gives the first one. */
export function freeIndex(area: MemArea, taken: TakenIndexes, memory: MemoryConfig, from = 0, double = false): number | null {
  const size = Object.values(AREAS).find((a) => a.area === area)?.size;
  if (!size) return null;
  const end = memory[size] - (double ? 1 : 0);
  for (let i = from; i < end; i++) {
    if (!taken[area].has(i) && !(double && taken[area].has(i + 1))) return i;
  }
  return null;
}

export function freeAddress(prefix: FreePrefix, taken: TakenIndexes, memory: MemoryConfig, double = false): string | null {
  const { area } = AREAS[prefix];
  const index = freeIndex(area, taken, memory, 0, double);
  return index === null ? null : formatAddress({ area, index });
}

/** What to offer for the typed text: a bare prefix asks for that area, no text for `usual`. */
export function freePrefixes(typed: string, kind: "bit" | "word" | "any", usual: FreePrefix[]): FreePrefix[] {
  const text = typed.trim().toUpperCase().replace(/^%/, "");
  if (!text) return usual;
  const prefix = (isSiemens() ? SIEMENS_PREFIXES[text] : text) as FreePrefix;
  if (!(prefix in AREAS)) return [];
  return kind === "any" || BIT_PREFIXES.includes(prefix) === (kind === "bit") ? [prefix] : [];
}
