/** A whole number written in the way that the user has chosen: decimal, hexadecimal or binary. */
export type ValueFormat = "dec" | "hex" | "bin";
export const VALUE_FORMATS: ValueFormat[] = ["dec", "hex", "bin"];

const SIGNED = new Set(["sint", "int", "dint", "lint"]);
const WIDTH: Record<string, number> = {
  sint: 8, usint: 8, byte: 8,
  int: 16, uint: 16, word: 16,
  dint: 32, udint: 32, dword: 32,
  lint: 64, ulint: 64, lword: 64,
};

/** `u_int` and `UInt` are the same type. */
const plain = (type: string) => type.toLowerCase().replace(/_/g, "");

/** Only whole numbers and bit strings have another way of writing. */
export const hasFormats = (type: string) => Object.hasOwn(WIDTH, plain(type));
export const isFormat = (value: unknown): value is ValueFormat => VALUE_FORMATS.includes(value as ValueFormat);

/** Whether a number goes into the type; bits also go into a signed one. */
export function fitsInto(n: bigint, type: string, bits: boolean): boolean {
  const width = BigInt(WIDTH[plain(type)] ?? 0);
  if (!width) return false;
  const half = SIGNED.has(plain(type)) ? 1n << (width - 1n) : 0n;
  return bits || !half ? n >= 0n && n < 1n << width : n >= -half && n < half;
}

/** `255`, `-1`, `16#00FF` or `2#0000_1111`; nothing for any other text. */
export function whole(text: string): bigint | null {
  const m = text.trim().replace(/_/g, "").match(/^([+-]?)(?:(16|8|2)#)?([\da-f]+)$/i);
  if (!m) return null;
  const [, sign, base, digits] = m;
  try {
    const n = BigInt(`${{ 16: "0x", 8: "0o", 2: "0b" }[base ?? ""] ?? ""}${digits}`);
    return sign === "-" ? -n : n;
  } catch {
    return null;
  }
}

/** The value as it is shown; without a format it stays as the controller gives it. */
export function formatted(value: string, type: string, format?: ValueFormat): string {
  const kind = plain(type);
  const width = WIDTH[kind];
  const n = format && width ? whole(value) : null;
  if (n === null || !width) return value;
  if (format === "dec") return (SIGNED.has(kind) ? BigInt.asIntN(width, n) : BigInt.asUintN(width, n)).toString();
  // A negative number has the bits that stand in the memory.
  const bits = BigInt.asUintN(width, n);
  if (format === "hex") return `16#${bits.toString(16).toUpperCase().padStart(width / 4, "0")}`;
  return `2#${bits.toString(2).padStart(width, "0").replace(/(?=(?:.{4})+$)(?!^)/g, "_")}`;
}

/** What the user has typed, as a value for the controller; the base may be left out where it is shown. */
export function typedValue(text: string, type: string, format?: ValueFormat): string {
  const kind = plain(type);
  const width = WIDTH[kind];
  if (!width) return text;
  const bare = !text.includes("#") && !/^[+-]/.test(text.trim());
  const n = whole(bare && format === "hex" ? `16#${text.trim()}` : bare && format === "bin" ? `2#${text.trim()}` : text);
  if (n === null) return text;
  // The bits of a signed number: 16#FFFF is -1.
  const bits = /#/.test(text) || (bare && (format === "hex" || format === "bin"));
  return (bits && SIGNED.has(kind) && n < 1n << BigInt(width) ? BigInt.asIntN(width, n) : n).toString();
}
