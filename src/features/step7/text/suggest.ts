/** What the list at the caret offers, and what the brackets around the caret ask for. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorItem } from "../../../shared/types/mirror";
import { offers, typeOf, type Scope } from "../model/operands";
import type { Code } from "./codeText";
import { callOf, funOf, functionsFor } from "./functions";
import { SCL_WORDS, SNIPPETS, STL } from "./words";

export interface Row {
  /** What the list shows and, without `body`, what is written. */
  text: string;
  note: string;
  kind: "word" | "snippet" | "function" | "name" | "block";
  /** Written instead of `text`; `§` is the place of the caret. */
  body?: string;
  item?: MirrorItem;
}

const MOST = 14;
/** One step of a name, whole. */
const STEP = '(?:"[^"]*"|[\\p{L}\\d_[\\]%])+';
/** A name with its members up to the end of the text; the last member can be empty yet. */
const WORD = new RegExp(`#?${STEP}(?:\\.(?:${STEP})?)*$|#$`, "u");
/** What stands before the quote of a name that is being written: `#` or the members above it. */
const PATH = new RegExp(`(?:#?${STEP}\\.(?:${STEP}\\.)*|#)$`, "u");

/** The name at the end of a line, also one that is still being written. */
export function nameBefore(line: string): string {
  // Quotes come in pairs, so a last one without its pair begins a name that is still being written.
  const open = (line.match(/"/g)?.length ?? 0) % 2 ? line.lastIndexOf('"') : -1;
  if (open >= 0) return (line.slice(0, open).match(PATH)?.[0] ?? "") + line.slice(open);
  return line.match(WORD)?.[0] ?? "";
}

/** The part of a name before the caret; nothing in a comment or a text. */
export function wordAt(text: string, caret: number): string {
  const line = text.slice(text.lastIndexOf("\n", caret - 1) + 1, caret);
  if (/^(?:[^"']|"[^"]*"|'[^']*')*\/\//.test(line) || (line.match(/'/g)?.length ?? 0) % 2) return "";
  const before = text.slice(0, caret);
  if (before.lastIndexOf("(*") > before.lastIndexOf("*)") || before.lastIndexOf("/*") > before.lastIndexOf("*/")) return "";
  return nameBefore(line);
}

/** `first`: the caret stands where an instruction of STL begins. */
export function rowsFor(word: string, line: string, code: Code, scope: Scope, blocks: Iterable<MirrorItem>): Row[] {
  const wanted = word.toLowerCase().replace(/^["#]/, "");
  // A number is no name.
  if ((!wanted && !/^["#]/.test(word)) || /^\d/.test(word)) return [];
  const rows: Row[] = [];
  const plain = !/["#.%[]/.test(word);
  const first = code === "STL" && /^\s*(?:[\p{L}\d_]+:\s*)?$/u.test(line);
  if (first) {
    for (const [op, [, about]] of STL()) if (op.toLowerCase().startsWith(wanted)) rows.push({ text: op, note: about, kind: "word" });
    return rows.filter((r) => r.text !== word).slice(0, MOST);
  }
  const scl = code === "SCL" && plain;
  if (scl) {
    // A template begins a statement, so nothing but blanks or a word like THEN stands before it.
    if (/^\s*$|(?:;|\b(?:THEN|ELSE|DO|OF|REPEAT)|:)\s*$/i.test(line)) {
      for (const [name, body] of SNIPPETS) if (name.toLowerCase().startsWith(wanted)) rows.push({ text: name, note: t("szablon"), kind: "snippet", body });
    }
    for (const w of SCL_WORDS) if (w.toLowerCase().startsWith(wanted)) rows.push({ text: w, note: "", kind: "word" });
  }
  const names = offers(word, "", scope, 12).map((o): Row => ({ text: o.text, note: `${o.type} ${o.note}`.trim(), kind: "name" }));
  const functions = scl ? functionsFor(wanted).map((f): Row => ({ text: f.name, note: f.about, kind: "function", body: callOf(f) })) : [];
  // Names that begin so come before a long list of conversions, but do not hide it.
  const some = functions.length ? Math.max(4, MOST - rows.length - functions.length) : MOST;
  rows.push(...names.slice(0, some), ...functions);
  if (!word.includes(".") && !word.startsWith("#")) {
    let room = 5;
    for (const item of blocks) {
      if (!room) break;
      if (!["FB", "FC"].includes(item.class ?? "") || !item.name.toLowerCase().includes(wanted)) continue;
      room -= 1;
      rows.splice(Math.min(rows.length, MOST - 2), 0, { text: `"${item.name}"`, note: item.class!, kind: "block", item });
    }
  }
  return rows.filter((r) => r.kind === "snippet" || r.text !== word).slice(0, MOST);
}

/** Enter begins a new line when the word is already whole; else it takes the marked row, as Tab always does. */
export const isWhole = (word: string, code: Code, scope: Scope): boolean =>
  code === "STL" || (SCL_WORDS as readonly string[]).includes(word.toUpperCase()) || !!funOf(word) || /\]$/.test(word) || !!typeOf(word, scope);

export interface Hint {
  name: string;
  params: string[];
  /** The one that is written now. */
  now: number;
  about: string;
}

/** The call around the caret with its parameters. */
export function hintAt(text: string, caret: number, scope: Scope): Hint | null {
  // A statement ends with a semicolon, so nothing before it counts.
  const from = Math.max(text.lastIndexOf(";", caret - 1) + 1, caret - 2000, 0);
  const part = text.slice(from, caret).replace(/\/\/[^\n]*|'[^'\n]*'/g, (x) => " ".repeat(x.length));
  let depth = 0;
  let commas = 0;
  let at = part.length - 1;
  for (; at >= 0; at--) {
    const c = part[at]!;
    if (c === ")" || c === "]") depth += 1;
    else if (c === "[" && depth) depth -= 1;
    else if (c === "(") {
      if (!depth) break;
      depth -= 1;
    } else if (c === "," && !depth) commas += 1;
  }
  if (at < 0) return null;
  const name = /(?:#?"[^"]+"|#?[\p{L}_][\p{L}\d_]*)(?:\.(?:"[^"]+"|[\p{L}\d_]+))*\s*$/u.exec(part.slice(0, at))?.[0].trim() ?? "";
  if (!name) return null;
  const fun = funOf(name);
  let params = fun?.params.map((p) => p.replace("=>", " =>"));
  let about = fun?.about ?? "";
  if (!params) {
    const bare = name.replace(/^#/, "").replace(/^"|"$/g, "");
    const type = name.startsWith("#") ? scope.local.find((m) => m.name.toLowerCase() === bare.toLowerCase())?.type : undefined;
    const members = scope.params?.(type ? type.replace(/^"|"$/g, "") : bare);
    if (!members?.length) return null;
    params = members.map((m) => `${m.name}: ${m.type}`);
    about = "";
  }
  // A parameter that is named counts, wherever it stands.
  const named = /(?:^|[(,])\s*"?([\p{L}_][\p{L}\d_]*)"?\s*(?::=|=>)[^,]*$/u.exec(part.slice(at))?.[1]?.toLowerCase();
  const place = named ? params.findIndex((p) => p.toLowerCase().split(/[: ]/)[0] === named) : commas;
  return { name, params, now: place < 0 ? commas : Math.min(place, params.length - 1), about };
}
