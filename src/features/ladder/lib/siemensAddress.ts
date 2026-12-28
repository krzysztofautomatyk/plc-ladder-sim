/**
 * Addresses as Siemens writes them, over the same process image. The counterpart
 * of `src-tauri/src/plc/siemens.rs`, where the table of all forms is.
 */
import type { Address, MemArea } from "../../../shared/lib/types";

/** First internal register that stands for the output words %QW. */
export const QW_BASE = 2048;
const TIMERS = 2048;
const COUNTERS = 3072;

const byteBit = (index: number) => `${Math.floor(index / 8)}.${index % 8}`;

export function formatSiemens(a: Address): string {
  const slice = a.bit != null ? `.X${a.bit}` : "";
  switch (a.area) {
    case "discrete":
      return `%I${byteBit(a.index)}`;
    case "coil":
      return `%Q${byteBit(a.index)}`;
    case "memory_bit":
      return `%M${byteBit(a.index)}`;
    case "input_reg":
      return `%IW${2 * a.index}${slice}`;
    case "memory_word":
      return a.index >= QW_BASE ? `%QW${2 * (a.index - QW_BASE)}${slice}` : `%MW${2 * a.index}${slice}`;
    case "constant":
      return String(a.index);
    case "holding": {
      // The first byte of a word is its high one.
      if (a.bit != null) return `%DB1.DBX${2 * a.index + (a.bit < 8 ? 1 : 0)}.${a.bit % 8}`;
      for (const [base, name, done, value] of [
        [TIMERS, "IEC_Timer", "Q", "ET"],
        [COUNTERS, "IEC_Counter", "QU", "CV"],
      ] as const) {
        const at = a.index - base;
        if (at >= 0 && at < 512) return `${name}_${at >> 1}_DB.${at % 2 ? done : value}`;
      }
      return `%DB1.DBW${2 * a.index}`;
    }
  }
}

const WORDS: Record<string, { area: MemArea; base: number; count: number }> = {
  IW: { area: "input_reg", base: 0, count: 1024 },
  MW: { area: "memory_word", base: 0, count: QW_BASE },
  QW: { area: "memory_word", base: QW_BASE, count: 2048 },
  "DB1.DBW": { area: "holding", base: 0, count: 2048 },
};
const BITS: Record<string, MemArea> = { I: "discrete", Q: "coil", M: "memory_bit" };

/** Text with or without `%` and quotes; also `T0.Q`, `T0.ET`, `C0.QU` and `C0.CV`. */
export function parseSiemens(raw: string): Address | null {
  const s = raw.trim().toUpperCase().replace(/"/g, "").replace(/^%/, "");
  let m = s.match(/^([IQM])(\d{1,4})\.([0-7])$/);
  if (m) {
    const byte = Number(m[2]);
    return byte < 512 ? { area: BITS[m[1]!]!, index: byte * 8 + Number(m[3]) } : null;
  }
  m = s.match(/^(IW|MW|QW|DB1\.DBW)(\d{1,4})(?:\.%?X(\d|1[0-5]))?$/);
  if (m) {
    const { area, base, count } = WORDS[m[1]!]!;
    const byte = Number(m[2]);
    // An odd byte would share memory with two words.
    if (byte % 2 || byte / 2 >= count) return null;
    return { area, index: base + byte / 2, ...(m[3] ? { bit: Number(m[3]) } : {}) };
  }
  m = s.match(/^DB1\.DBX(\d{1,4})\.([0-7])$/);
  if (m) {
    const byte = Number(m[1]);
    if (byte >= 4096) return null;
    return { area: "holding", index: byte >> 1, bit: Number(m[2]) + (byte % 2 ? 0 : 8) };
  }
  m = s.match(/^(?:IEC_(TIMER|COUNTER)_(\d{1,3})_DB|([TC])(\d{1,3}))(?:\.(Q|ET|QU|QD|CV))?$/);
  if (m) {
    const timer = (m[1] ?? m[3])!.startsWith("T");
    const number = Number(m[2] ?? m[4]);
    const field = m[5] ?? (m[3] ? "Q" : "");
    const done = field.startsWith("Q");
    if (number > 255 || !field || (!done && (field === "ET") !== timer)) return null;
    if (timer && done && field !== "Q") return null;
    return { area: "holding", index: (timer ? TIMERS : COUNTERS) + 2 * number + (done ? 1 : 0) };
  }
  return null;
}

/** Whether more typing can turn this text into an address. */
export function siemensPossible(raw: string, kind: "bit" | "word" | "any"): boolean {
  const s = raw.trim().toUpperCase().replace(/"/g, "").replace(/^%/, "");
  if (s === "") return raw.startsWith("%") || raw.startsWith('"');
  const bit = kind !== "word";
  const word = kind !== "bit";
  if (bit && /^[IQM](\d{1,3}(\.[0-7]?)?)?$/.test(s)) return Number(s.match(/\d+/)?.[0] ?? 0) < 512;
  // A bit of a word starts like the word.
  if (/^(I|M|Q|IW|MW|QW)$/.test(s)) return true;
  if (/^(IW|MW|QW|DB1\.DBW)\d{1,4}$/.test(s)) return parseSiemens(s) !== null || s.length < (s.startsWith("DB") ? 11 : 6);
  if (bit && /^(IW|MW|QW|DB1\.DBW)\d{1,4}\.(%?X?\d{0,2})$/.test(s)) return true;
  if (bit && /^DB1\.DBX(\d{1,4}(\.[0-7]?)?)?$/.test(s)) return true;
  if ("DB1.DBW".startsWith(s)) return true;
  const m = s.match(/^(IEC_TIMER_|IEC_COUNTER_|[TC])(\d{0,3})(.*)$/);
  if (m) {
    const rest = m[1]!.length === 1 ? m[3]! : m[3]!.replace(/^_DB/, "");
    if (Number(m[2]) > 255) return false;
    if (m[1]!.length > 1 && "_DB".startsWith(m[3]!)) return true;
    const ends = [...(bit ? [".Q", ".QU", ".QD"] : []), ...(word ? [".ET", ".CV"] : [])];
    return m[2] !== "" && ends.some((end) => end.startsWith(rest));
  }
  return "IEC_TIMER_".startsWith(s) || "IEC_COUNTER_".startsWith(s);
}
