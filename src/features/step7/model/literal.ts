/** A whole number in a program, written another way: `16#047E`, `1150` and `2#0000_0100_0111_1110` are the same. */
import { fitsInto, formatted, hasFormats, VALUE_FORMATS, whole, type ValueFormat } from "../../../shared/lib/valueFormat";
import type { MirrorPart } from "../../../shared/types/mirror";
import { pinsOf, pinType } from "./instructions";
import { typeOf, type Scope } from "./operands";

const LITERAL = /^(?:((?:[SUDL]|US|UD|UL)?INT|BYTE|[DL]?WORD)#|(B|W|DW)#(?=16#))?([+-]?\d[\d_]*|16#[\da-f_]+|8#[0-7_]+|2#[01_]+)$/i;
const SHORT: Record<string, string> = { B: "Byte", W: "Word", DW: "DWord" };
const BITS = ["Word", "DWord", "LWord"];

export interface Written {
  format: ValueFormat;
  text: string;
  /** The number stands like this in the program now. */
  now: boolean;
}

/** The ways to write a number for a variable of this type; none for a name, a time or a Real. */
export function writings(text: string, type = ""): Written[] {
  const [, prefix = "", short = "", number = ""] = text.trim().match(LITERAL) ?? [];
  if (!number) return [];
  const known = prefix || SHORT[short.toUpperCase()] || type;
  if (known && !hasFormats(known)) return [];
  const now: ValueFormat | "" = number.startsWith("16#") ? "hex" : number.startsWith("2#") ? "bin" : number.startsWith("8#") ? "" : "dec";
  const n = whole(number);
  // A number that does not go into the type stays as it is: it would become another one.
  const as = (known ? [known] : [...BITS, "Int", "DInt", "LInt"]).find((one) => n !== null && fitsInto(n, one, now !== "dec"));
  if (!as) return [];
  return VALUE_FORMATS.map((format) => ({ format, text: format === now ? text.trim() : `${prefix && `${prefix}#`}${formatted(number, as, format)}`, now: format === now }));
}

/** The type that a number at a pin has; a MOVE takes it from its other side. */
export function typeAt(part: MirrorPart, pin: string, scope: Scope): string {
  const own = pinType(part, pin);
  if (own || part.name !== "Move") return own;
  const { outs } = pinsOf(part);
  return outs.map((out) => typeOf(part.writes?.[out]?.[0] ?? "", scope)).find(Boolean) ?? "";
}
