/** Slider and range of a register in a watch table. */
import type { WatchItem } from "../types";

const WORD_MAX = 65535;
const isWordValue = (n: unknown): n is number => typeof n === "number" && Number.isInteger(n) && n >= 0 && n <= WORD_MAX;

/** Slider and range of a register. The usual range is not kept, and one that is upside down is no range. */
export function normalizeRange(raw: { slider?: unknown; min?: unknown; max?: unknown }): Pick<WatchItem, "slider" | "min" | "max"> {
  const min = isWordValue(raw.min) ? raw.min : 0;
  const max = isWordValue(raw.max) ? raw.max : WORD_MAX;
  return {
    ...(raw.slider === true ? { slider: true } : {}),
    ...(min > 0 && min < max ? { min } : {}),
    ...(max < WORD_MAX && min < max ? { max } : {}),
  };
}
