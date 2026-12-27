/** Tags to offer while an address is typed. */
import type { PlcSymbol } from "../../../shared/lib/types";
import { formatAddress } from "./addressFormat";

export interface Suggestion {
  address: string;
  name: string;
  comment: string;
  /** Not a tag but an address that nothing uses yet. */
  free?: boolean;
}

export const isBitTag = (s: PlcSymbol) =>
  s.area === "coil" || s.area === "discrete" || s.area === "memory_bit";

/** Best matches first: address or name that begins with the text, then the rest. */
export function suggestAddresses(
  query: string,
  symbols: PlcSymbol[],
  kind: "bit" | "word" | "any",
  limit = 8,
): Suggestion[] {
  const q = query.trim().toLowerCase();
  const rank = (s: PlcSymbol): number => {
    if (!q) return 0;
    const address = formatAddress({ area: s.area, index: s.index }).toLowerCase();
    const name = s.name.toLowerCase();
    if (address === q || name === q) return 0;
    if (name.startsWith(q)) return 1;
    if (address.startsWith(q)) return 2;
    if (name.includes(q)) return 3;
    return s.comment.toLowerCase().includes(q) ? 4 : -1;
  };
  return symbols
    .filter((s) => kind === "any" || isBitTag(s) === (kind === "bit"))
    .map((s) => ({ s, r: rank(s) }))
    .filter((x) => x.r >= 0)
    .sort((a, b) => a.r - b.r || a.s.index - b.s.index)
    .slice(0, limit)
    .map(({ s }) => ({
      address: formatAddress({ area: s.area, index: s.index }),
      name: s.name,
      comment: s.comment,
    }));
}
