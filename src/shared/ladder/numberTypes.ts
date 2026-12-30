/**
 * Number types of MATH, MOVE, CMP and CONV. The counterpart of
 * `src-tauri/src/plc/compiler/numbers.rs`: a 32-bit number takes two registers,
 * the upper word in the first one.
 */
import { t } from "../i18n/index.svelte";
import type { Address, LadderElement, MemorySnapshot, NumType } from "../types";
import { bankOf } from "./address/banks";
import { formatAddress, isSiemens, parseVarString } from "./address/addressFormat";
import { readMemoryValue } from "./memoryRead";

export const NUM_TYPES: NumType[] = ["word", "int", "d_int", "real"];

/** Name in the notation and on the box. */
export const NUM_NAMES: Record<NumType, string> = { word: "WORD", int: "INT", d_int: "DINT", real: "REAL" };

export const isDouble = (type: NumType) => type === "d_int" || type === "real";

/** Type of a box that has one; new boxes of a project for Siemens count in INT. */
export const newBoxType = (): { data_type?: NumType } => (isSiemens() ? { data_type: "int" } : {});

/** Type of the number that one operand of an element holds. */
export function typeOfField(el: LadderElement, key: string): NumType {
  if (el.type === "convert") return key === "dest" ? el.to : el.from;
  const type = ("data_type" in el && el.data_type) || "word";
  if (el.type !== "function") return type;
  // As `FnOp::types` in the backend.
  if (key === "a" && el.op === "mux") return "int";
  if (key === "a" && el.op === "sel") return "word";
  if ((key === "dest" && el.op === "norm_x") || (key === "b" && el.op === "scale_x")) return "real";
  return type;
}

/** The operands of an element whose number takes two registers. */
export function doublesOf(el: LadderElement): { key: string; address: Address }[] {
  return ["a", "b", "c", "d", "source", "dest"].flatMap((key) => {
    const address = (el as unknown as Record<string, Address | null | undefined>)[key];
    return address && address.area !== "constant" && isDouble(typeOfField(el, key)) ? [{ key, address }] : [];
  });
}

export const secondWord = (a: Address): Address => ({ area: a.area, index: a.index + 1 });

const view = new DataView(new ArrayBuffer(4));

function numberOf(type: NumType, bits: number): number {
  view.setUint32(0, bits);
  switch (type) {
    case "word":
      return view.getUint16(2);
    case "int":
      return view.getInt16(2);
    case "d_int":
      return view.getInt32(0);
    case "real":
      return view.getFloat32(0);
  }
}

function constantOf(type: NumType, bits: number): Address {
  const index = bits & 0xffff;
  return isDouble(type) ? { area: "constant", index, high: bits >>> 16 } : { area: "constant", index };
}

const RANGES = { word: [0, 65535], int: [-32768, 32767], d_int: [-2147483648, 2147483647] } as const;

/** A number that a box reads: 100, -5, 3.5 or 1e6 for REAL, 16#FF for a whole one. */
export function parseNumber(type: NumType, raw: string): Address | null {
  const text = raw.trim();
  if (type === "real") {
    if (!/^[+-]?(\d+([.,]\d*)?|[.,]\d+)(e[+-]?\d+)?$/i.test(text)) return null;
    const n = Math.fround(Number(text.replace(",", ".")));
    if (!Number.isFinite(n)) return null;
    view.setFloat32(0, n);
    return constantOf(type, view.getUint32(0));
  }
  const hex = text.match(type === "d_int" ? /^16#([\da-f]{1,8})$/i : /^16#([\da-f]{1,4})$/i);
  if (hex) return constantOf(type, parseInt(hex[1]!, 16));
  if (!/^-?\d{1,10}$/.test(text)) return null;
  const n = Number(text);
  const [low, high] = RANGES[type];
  return n >= low && n <= high ? constantOf(type, n >>> 0) : null;
}

/** Whether more typing can turn this text into a number of the type. */
export function numberPossible(type: NumType, text: string): boolean {
  if (type === "real") return /^[+-]?(\d*([.,]\d*)?)(e[+-]?\d{0,2})?$/i.test(text);
  if (/^16#[\da-f]*$/i.test(text)) return text.length <= (isDouble(type) ? 11 : 7);
  return (text === "-" && type !== "word") || parseNumber(type, text) !== null;
}

/** A number as a person writes it. */
export function numberText(type: NumType, n: number): string {
  if (type !== "real" || !Number.isFinite(n)) return String(n);
  // The shortest text that is the same 32-bit number again.
  for (let digits = 1; digits < 9; digits++) {
    const short = Number(n.toPrecision(digits));
    if (Math.fround(short) === n) return String(short);
  }
  return String(n);
}

/** A constant without an upper word is the plain number, as in the backend. */
function constantNumber(type: NumType, a: Address): number {
  if (!isDouble(type) || a.high != null) return numberOf(type, (a.high ?? 0) * 0x10000 + a.index);
  return a.index;
}

/** The two registers of a 32-bit number have a name of their own in a PLC of Siemens. */
const DOUBLE_NAMES = { "%MW": "%MD", "%IW": "%ID", "%QW": "%QD", "%DB1.DBW": "%DB1.DBD" } as const;

/** An operand as a person types it. */
export function operandText(a: Address, type: NumType): string {
  if (a.area === "constant") return numberText(type, constantNumber(type, a));
  const text = formatAddress(a);
  if (!isDouble(type) || !isSiemens()) return text;
  const found = Object.entries(DOUBLE_NAMES).find(([word]) => text.startsWith(word));
  return found ? found[1] + text.slice(found[0].length) : text;
}

/** %MD20 and %DB1.DBD4 as the address of their first word. */
export function parseDouble(text: string): Address | null {
  if (!isSiemens()) return null;
  const word = text.trim().replace(/^%?(M|I|Q|DB1\.DB)D(?=\d)/i, "$1W");
  return word === text.trim() ? null : (parseVarString(word)?.address ?? null);
}

/** Why a 32-bit number has no room here, else null. */
export function doubleError(a: Address): string | null {
  if (a.area === "constant") return null;
  if (bankOf(a) || bankOf(secondWord(a))) {
    return t("{0} należy do timera albo licznika, a liczba 32-bitowa potrzebuje dwóch zwykłych rejestrów.", formatAddress(a));
  }
  return null;
}

/** The number behind an operand in the live image. */
export function readNumber(memory: MemorySnapshot | null | undefined, a: Address, type: NumType): number {
  if (a.area === "constant") return constantNumber(type, a);
  const first = readMemoryValue(memory, a);
  if (!isDouble(type)) return numberOf(type, first);
  return numberOf(type, first * 0x10000 + readMemoryValue(memory, secondWord(a)));
}

/** Address and live value for a row of a box. */
export function liveOperand(memory: MemorySnapshot | null | undefined, a: Address, type: NumType): { addr: string; val: string } {
  return { addr: operandText(a, type), val: numberText(type, readNumber(memory, a, type)) };
}
