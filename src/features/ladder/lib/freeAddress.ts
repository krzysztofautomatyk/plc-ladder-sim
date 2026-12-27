/** The first address of an area that neither the program nor the tags use. */
import type { MemArea, MemoryConfig, PlcProgramUnit, PlcSymbol } from "../../../shared/lib/types";
import { formatAddress } from "./addressFormat";
import { collectProgramUsage } from "./addressUsage";

export type FreePrefix = "I" | "Q" | "M" | "R" | "MR";

const AREAS: Record<FreePrefix, { area: MemArea; size: keyof MemoryConfig }> = {
  I: { area: "discrete", size: "inputs" },
  Q: { area: "coil", size: "outputs" },
  M: { area: "memory_bit", size: "markers" },
  R: { area: "holding", size: "data16" },
  MR: { area: "memory_word", size: "internal16" },
};

export const BIT_PREFIXES: FreePrefix[] = ["I", "Q", "M"];

/** Indexes taken in each area, by the programs and by the tags. */
export type TakenIndexes = Record<MemArea, Set<number>>;

export function takenIndexes(programs: PlcProgramUnit[], symbols: PlcSymbol[]): TakenIndexes {
  const { byArea } = collectProgramUsage(programs);
  const taken = Object.fromEntries(
    Object.entries(byArea).map(([area, indexes]) => [area, new Set(indexes)]),
  ) as TakenIndexes;
  for (const s of symbols) taken[s.area].add(s.index);
  return taken;
}

export function freeIndex(area: MemArea, taken: TakenIndexes, memory: MemoryConfig, from = 0): number | null {
  const size = Object.values(AREAS).find((a) => a.area === area)?.size;
  if (!size) return null;
  for (let i = from; i < memory[size]; i++) if (!taken[area].has(i)) return i;
  return null;
}

export function freeAddress(prefix: FreePrefix, taken: TakenIndexes, memory: MemoryConfig): string | null {
  const { area } = AREAS[prefix];
  const index = freeIndex(area, taken, memory);
  return index === null ? null : formatAddress({ area, index });
}

/** What to offer for the typed text: a bare prefix asks for that area, no text for `usual`. */
export function freePrefixes(typed: string, kind: "bit" | "word" | "any", usual: FreePrefix[]): FreePrefix[] {
  const text = typed.trim().toUpperCase().replace(/^%/, "");
  if (!text) return usual;
  const prefix = text as FreePrefix;
  if (!(prefix in AREAS)) return [];
  return kind === "any" || BIT_PREFIXES.includes(prefix) === (kind === "bit") ? [prefix] : [];
}
