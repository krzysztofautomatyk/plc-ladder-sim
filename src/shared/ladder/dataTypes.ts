/**
 * The data types of TIA Portal for members of a data block. The simulator calculates with
 * `TYPES` in `blocks.ts`; the others are declared here and live in the PLC only.
 */

import { perLanguage, t } from "../i18n/index.svelte";

export const DECLARED = perLanguage((): { title: string; types: string[] }[] => [
  { title: t("Liczby i bity"), types: ["Byte", "DWord", "SInt", "USInt", "DInt", "UDInt", "Real", "LReal"] },
  { title: t("Czas i data"), types: ["Time", "Date", "Time_Of_Day", "DTL"] },
  { title: t("Tekst"), types: ["Char", "WChar", "String", "WString"] },
  { title: t("Timery i liczniki"), types: ["IEC_TIMER", "IEC_COUNTER", "TON_TIME", "TOF_TIME", "TP_TIME", "TONR_TIME", "CTU_INT", "CTD_INT", "CTUD_INT"] },
  { title: t("Tylko S7-1500"), types: ["LWord", "LInt", "ULInt", "S5Time", "LTime", "LTime_Of_Day", "Date_And_Time", "LDT"] },
]);

const CALCULATED = ["Bool", "Int", "UInt", "Word"];
const SHORT: Record<string, string> = { tod: "Time_Of_Day", ltod: "LTime_Of_Day", dt: "Date_And_Time", date_and_ltime: "LDT" };
const known = new Map([...CALCULATED, ...DECLARED().flatMap((g) => g.types)].map((type) => [type.toLowerCase(), type]));

/** The type as TIA Portal writes it, or null when there is none like this. */
export function typeOf(text: string): string | null {
  const type = text.trim().replace(/\s+/g, " ");
  const simple = known.get(type.toLowerCase()) ?? SHORT[type.toLowerCase()];
  if (simple) return simple;
  const string = type.match(/^(w?)string ?\[ ?(\d{1,5}) ?\]$/i);
  if (string) {
    const length = Number(string[2]);
    if (length < 1 || length > (string[1] ? 16382 : 254)) return null;
    return `${string[1] ? "WString" : "String"}[${length}]`;
  }
  const array = type.match(/^array ?\[([^\]]+)\] ?of (.+)$/i);
  if (array) {
    const limits = array[1]!.split(",").map((part) => part.trim().match(/^(-?\d{1,10}) ?\.\. ?(-?\d{1,10})$/));
    if (limits.length > 6 || limits.some((l) => !l || Number(l[1]) > Number(l[2]))) return null;
    const of = /^array/i.test(array[2]!) ? null : typeOf(array[2]!);
    return of && `Array[${limits.map((l) => `${Number(l![1])}..${Number(l![2])}`).join(", ")}] of ${of}`;
  }
  // A PLC data type of the project in TIA Portal.
  return /^"[^"&<>]{1,120}"$/.test(type) ? type : null;
}

const INTEGERS: Record<string, [bigint, bigint]> = {
  SInt: [-128n, 127n],
  USInt: [0n, 255n],
  Int: [-32768n, 32767n],
  UInt: [0n, 65535n],
  DInt: [-2147483648n, 2147483647n],
  UDInt: [0n, 4294967295n],
  LInt: [-(2n ** 63n), 2n ** 63n - 1n],
  ULInt: [0n, 2n ** 64n - 1n],
};
const BITS: Record<string, number> = { Byte: 8, Word: 16, DWord: 32, LWord: 64 };
/** Prefix, and what follows it. */
const DURATION: Record<string, [string, RegExp]> = {
  Time: ["T#", /^-?(\d+d_?)?(\d+h_?)?(\d+m_?)?(\d+s_?)?(\d+ms)?$/i],
  S5Time: ["S5T#", /^(\d+h_?)?(\d+m_?)?(\d+s_?)?(\d+ms)?$/i],
  LTime: ["LT#", /^-?(\d+d_?)?(\d+h_?)?(\d+m_?)?(\d+s_?)?(\d+ms_?)?(\d+us_?)?(\d+ns)?$/i],
};
const MOMENT: Record<string, [string, boolean, boolean, string]> = {
  Date: ["D#", true, false, "D#2026-12-28"],
  Time_Of_Day: ["TOD#", false, true, "TOD#12:30:00"],
  LTime_Of_Day: ["LTOD#", false, true, "LTOD#12:30:00"],
  Date_And_Time: ["DT#", true, true, "DT#2026-12-28-12:30:00"],
  LDT: ["LDT#", true, true, "LDT#2026-12-28-12:30:00"],
  DTL: ["DTL#", true, true, "DTL#2026-12-28-12:30:00"],
};

const base = (type: string) => type.replace(/\[\d+\]$/, "");

/** Whether a member of this type has one start value that can be typed here. */
export const hasStart = (type: string): boolean =>
  type === "Bool" || [INTEGERS, BITS, DURATION, MOMENT].some((group) => type in group) || /^(L?Real|W?Char|W?String)$/.test(base(type));

const good = (value: string) => ({ value });
const bad = (error: string) => ({ error });

function moment(text: string, date: boolean, time: boolean): boolean {
  const m = text.match(/^(?:(\d{4})-(\d{1,2})-(\d{1,2}))?(-)?(?:(\d{1,2}):(\d{1,2}):(\d{1,2})(?:\.\d{1,9})?)?$/);
  if (!m || !!m[1] !== date || !!m[5] !== time || !!m[4] !== (date && time)) return false;
  if (time && (Number(m[5]) > 23 || Number(m[6]) > 59 || Number(m[7]) > 59)) return false;
  if (!date) return true;
  const day = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])));
  return day.getUTCMonth() === Number(m[2]) - 1 && day.getUTCDate() === Number(m[3]);
}

/** A typed start value as TIA Portal reads it, or why the type cannot have it. Empty is the usual one. */
export function startOfType(text: string, type: string): { value: string } | { error: string } {
  const typed = text.trim();
  if (!typed) return good("");
  if (!hasStart(type)) return bad(t("Wartości tego typu ustaw w TIA Portal"));
  if (type === "Bool") {
    const value = { true: "TRUE", "1": "TRUE", false: "FALSE", "0": "FALSE" }[typed.toLowerCase()];
    return value ? good(value) : bad(t("TRUE albo FALSE"));
  }
  const limits = INTEGERS[type];
  const bits = BITS[type];
  if (limits || bits) {
    const [low, high] = limits ?? [0n, 2n ** BigInt(bits!) - 1n];
    const plain = typed.replace(/_/g, "");
    const based = plain.match(/^(?:16#([\da-f]+)|8#([0-7]+)|2#([01]+))$/i);
    const digits = based && (based[1] ? `0x${based[1]}` : based[2] ? `0o${based[2]}` : `0b${based[3]}`);
    if (!digits && !/^[+-]?\d+$/.test(plain)) return bad(bits ? t("Np. 16#FF") : t("Liczba całkowita"));
    const value = BigInt(digits ?? plain.replace("+", ""));
    if (value < low || value > high) return bad(bits ? t("Najwyżej {0} bitów", bits) : t("Od {0} do {1}", low.toString(), high.toString()));
    if (bits) return good(`16#${value.toString(16).toUpperCase()}`);
    return good(digits ? plain.toUpperCase() : value.toString());
  }
  if (type === "Real" || type === "LReal") {
    const number = typed.replace(",", ".");
    if (!/^[+-]?\d+(\.\d+)?(e[+-]?\d+)?$/i.test(number)) return bad(t("Liczba, np. 1.5"));
    const size = Math.abs(Number(number));
    if (size > (type === "Real" ? 3.402823e38 : Number.MAX_VALUE)) return bad(t("Za duża liczba dla {0}", type));
    return good(/[.e]/i.test(number) ? number : `${number}.0`);
  }
  const duration = DURATION[type];
  if (duration) {
    const rest = typed.replace(/^(S5TIME|S5T|LTIME|LT|TIME|T)#/i, "");
    return rest && duration[1].test(rest) && /\d/.test(rest) ? good(duration[0] + rest.toLowerCase()) : bad(t("Np. {0}1m30s", duration[0]));
  }
  const at = MOMENT[type];
  if (at) {
    const rest = typed.replace(/^[a-z_]+#/i, "");
    return moment(rest, at[1], at[2]) ? good(at[0] + rest) : bad(t("Np. {0}", at[3]));
  }
  // Text: the quotes may be left out.
  const wide = type.startsWith("W");
  const quoted = typed.replace(/^W(STRING|CHAR)#/i, "");
  const inner = /^'.*'$/s.test(quoted) && quoted.length > 1 ? quoted.slice(1, -1) : quoted;
  if (/(^|[^$])(\$\$)*'/.test(inner)) return bad(t("Apostrof w tekście zapisz jako $'"));
  if (!wide && [...inner].some((c) => c.codePointAt(0)! > 255)) return bad(t("Polskie litery mieszczą się w {0}", type.includes("Char") ? "WChar" : "WString"));
  const length = inner.replace(/\$([\da-f]{4}|[\da-f]{2}|.)/gi, "x").length;
  const most = type.endsWith("Char") ? 1 : Number(type.match(/\[(\d+)\]/)?.[1] ?? 254);
  if (length > most) return bad(most === 1 ? t("Jeden znak") : t("Najwyżej {0} znaków", most));
  return good(`${wide ? (type === "WChar" ? "WCHAR#" : "WSTRING#") : ""}'${inner}'`);
}
