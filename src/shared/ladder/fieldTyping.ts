/** Typing rules for the values of an instruction: addresses, tags, times and numbers. */
import type { MemoryConfig, NumType, PlcSymbol } from "../types";
import { fromStart, numberRule, type TypingRule } from "../lib/typingRules";
import { COUNTER_HR_BASE, isSiemens, TIMER_HR_BASE } from "./address/addressFormat";
import { isDouble, numberPossible } from "./numberTypes";
import { siemensPossible } from "./address/siemensAddress";
import { isBitTag } from "./address/addressSuggest";
import {
  addressError,
  INPUT_REGISTERS,
  MAX_MS,
  newTagError,
  parseTime,
  splitNamed,
  tagNameLength,
  type FieldKind,
} from "./elementFields";

type Range = [first: number, end: number];

/** Indexes that exist behind each prefix. */
function rangesOf(prefix: string, memory: MemoryConfig): Range[] {
  switch (prefix) {
    case "I":
      return [[0, memory.inputs]];
    case "Q":
      return [[0, memory.outputs]];
    case "M":
      return [[0, memory.markers]];
    case "MR":
      return [[0, memory.internal16]];
    case "IW":
      return [[0, INPUT_REGISTERS]];
    case "R":
    case "MW":
      return [
        [0, memory.data16],
        [TIMER_HR_BASE, TIMER_HR_BASE + 512],
        [COUNTER_HR_BASE, COUNTER_HR_BASE + 512],
      ];
    default:
      return [[0, 256]]; // T, C, TV, CV
  }
}

/** Can more digits after these ones give an index in one of the ranges? */
function indexPossible(digits: string, ranges: Range[]): boolean {
  for (let more = 0; digits.length + more <= 5; more++) {
    const first = Number(digits) * 10 ** more;
    const last = first + 10 ** more - 1;
    if (ranges.some(([from, end]) => first < end && last >= from)) return true;
  }
  return false;
}

const ADDRESS = /^%?(TV|CV|MR|IW|MW|T|C|I|Q|M|R)(?:(\d{1,5})(?:(\.)(\d|1[0-5])?)?)?$/i;

function addressPossible(text: string, kind: "bit" | "word" | "any", memory: MemoryConfig): boolean {
  if (isSiemens()) return siemensPossible(text, kind);
  if (text === "%") return true;
  const m = text.match(ADDRESS);
  if (!m) return false;
  const [, token, digits, dot] = m;
  const prefix = token!.toUpperCase();
  const ranges = rangesOf(prefix, memory);
  if (!digits) return true;
  if (!dot) return indexPossible(digits, ranges);
  if (kind === "word" || !["R", "MW", "MR", "IW"].includes(prefix)) return false;
  return ranges.some(([from, end]) => Number(digits) >= from && Number(digits) < end);
}

/** Text that the list of tags can still answer. */
function tagPossible(text: string, kind: "bit" | "word" | "any", symbols: PlcSymbol[]): boolean {
  const q = text.toLowerCase();
  if (/^\s/.test(q)) return false;
  return symbols.some((s) => {
    const name = s.name.toLowerCase();
    if (name.startsWith(q)) return true;
    if (kind !== "any" && isBitTag(s) !== (kind === "bit")) return false;
    return name.includes(q) || s.comment.toLowerCase().includes(q);
  });
}

/** "I5 St" on the way to a new tag. */
function newTagPossible(
  text: string,
  kind: "bit" | "word",
  symbols: PlcSymbol[],
  memory: MemoryConfig,
): boolean {
  if (!/^\S+ \S*$/.test(text)) return false;
  const typed = text.endsWith(" ") ? "" : text.split(" ")[1]!;
  if (!(isSiemens() ? /^(?:[\p{L}_][\p{L}\d_.]*)?$/u : /^(?:[\p{L}_][\p{L}\d_]*)?$/u).test(typed) || typed.length > tagNameLength()) return false;
  // The name is not finished: only the address can be wrong already.
  const named = splitNamed(`${text.split(" ")[0]} _`);
  if (!named || addressError(named.address, kind, memory)) return false;
  const old = symbols.find((s) => s.area === named.address.area && s.index === named.address.index);
  return old
    ? old.name.toLowerCase().startsWith(typed.toLowerCase())
    : newTagError({ ...named, name: "_" }, []) === null;
}

/** A 32-bit address of Siemens is typed like the one of its first word. */
const asWord = (text: string) => text.replace(/^(%?)(M|I|Q|DB1\.DB)D/i, "$1$2W");

/** With `naming` an address may be followed by the name of a new tag; `constants` is the type of a number that can stand here. */
export function addressRule(
  kind: "bit" | "word" | "any",
  symbols: PlcSymbol[],
  memory: MemoryConfig,
  naming = false,
  constants: NumType | null = null,
  double = false,
): TypingRule {
  return {
    accepts: fromStart(
      (text) =>
        text === "" ||
        addressPossible(double && isSiemens() ? asWord(text) : text, kind, memory) ||
        (constants !== null && numberPossible(constants, text)) ||
        tagPossible(text, kind, symbols) ||
        (naming && kind !== "any" && newTagPossible(text, kind, symbols, memory)),
    ),
    zero: /^%?(TV|CV|MR|IW|MW|T|C|I|Q|M|R)0$/i,
  };
}

const NUMBER = String.raw`\d+(?:[.,]\d{0,3})?\s*`;
/** "500", "1.5s", "T#2s", "1m 30s" and everything on the way there. */
const TIME = new RegExp(`^(?:t#?|(?:t#)?(?:${NUMBER}(?:ms|min|s|m|h)\\s*)*(?:${NUMBER}(?:mi?)?)?)$`, "i");

export const TIME_RULE: TypingRule = {
  accepts: fromStart((text) => TIME.test(text) && (parseTime(text) ?? 0) <= MAX_MS),
  zero: /^0$/,
};

/** Number of a timer or counter, with or without its letter. */
function instanceRule(letter: "T" | "C", size: number): TypingRule {
  const number = numberRule(0, Math.max(0, size - 1));
  const possible = (text: string) => {
    const m = text.toUpperCase().match(new RegExp(`^${letter}?(\\d*)$`));
    return !!m && number.accepts(m[1]!, m[1]!);
  };
  return { accepts: possible, zero: new RegExp(`^${letter}?0$`, "i") };
}

/** `type` is the number type of a word; `constants` tells whether a number can stand there. */
export function fieldRule(
  kind: FieldKind,
  symbols: PlcSymbol[],
  memory: MemoryConfig,
  type: NumType = "word",
  constants = true,
): TypingRule {
  switch (kind) {
    case "bit":
    case "word":
      return addressRule(kind, symbols, memory, true, kind === "word" && constants ? type : null, isDouble(type));
    case "time":
      return TIME_RULE;
    case "count":
      return numberRule(1, 65535);
    case "timer":
      return instanceRule("T", memory.timers);
    case "counter":
      return instanceRule("C", memory.counters);
  }
}
