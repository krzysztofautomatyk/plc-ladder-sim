/** The Watch list of the simulated CPU, as it stands in the project. */
export const WATCH = "s7:watch";
export type Sliders = Record<string, [number, number]>;

const isRange = (r: unknown): r is [number, number] => Array.isArray(r) && r.length === 2 && r.every((n) => typeof n === "number") && r[0] < r[1];

/** What is not one is left out: the file may come from another version or from GitHub. */
export function readWatch(text: string): { list: string[]; sliders: Sliders } {
  try {
    const kept = JSON.parse(text || "{}") as { list?: unknown; sliders?: unknown } | null;
    const list = Array.isArray(kept?.list) ? [...new Set(kept.list.filter((n): n is string => typeof n === "string"))] : [];
    const sliders = Object.entries((kept?.sliders ?? {}) as Record<string, unknown>).filter((one): one is [string, [number, number]] => isRange(one[1]));
    return { list, sliders: Object.fromEntries(sliders) };
  } catch {
    return { list: [], sliders: {} };
  }
}
