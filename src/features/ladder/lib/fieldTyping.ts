/** Typing rules for the values of an instruction: addresses, tags, times and numbers. */
import type { MemoryConfig, PlcSymbol } from "../../../shared/lib/types";
import { fromStart, numberRule, type TypingRule } from "../../../shared/lib/typingRules";
import { COUNTER_HR_BASE, TIMER_HR_BASE } from "./addressFormat";
import { isBitTag } from "./addressSuggest";
import { INPUT_REGISTERS, MAX_MS, parseTime, type FieldKind } from "./elementFields";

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

export function addressRule(
  kind: "bit" | "word" | "any",
  symbols: PlcSymbol[],
  memory: MemoryConfig,
): TypingRule {
  return {
    accepts: fromStart(
      (text) => text === "" || addressPossible(text, kind, memory) || tagPossible(text, kind, symbols),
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

export function fieldRule(kind: FieldKind, symbols: PlcSymbol[], memory: MemoryConfig): TypingRule {
  switch (kind) {
    case "bit":
    case "word":
      return addressRule(kind, symbols, memory);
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
