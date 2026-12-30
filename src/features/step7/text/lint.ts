/** What is wrong in SCL and STL, told while one types. Only what the simulator would refuse as well. */
import { t } from "../../../shared/i18n/index.svelte";
import { unknown, type Scope } from "../model/operands";
import { pieces, STL_LINE, type Code } from "./codeText";
import { checkCalls } from "./calls";
import { checkTypes, type Token } from "./types";
import { STL } from "./words";

export interface Fault {
  /** From 1. */
  line: number;
  from: number;
  to: number;
  text: string;
  /** It may be right: the name is not known here. */
  mild?: boolean;
}

export function lint(text: string, language: Code, scope: Scope): Fault[] {
  const starts = [0];
  for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) starts.push(i + 1);
  const lineOf = (at: number) => {
    let [low, high] = [0, starts.length - 1];
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (starts[mid]! <= at) low = mid;
      else high = mid - 1;
    }
    return low + 1;
  };
  const faults: Fault[] = [];
  const tell = (from: number, length: number, said: string, mild = false) => faults.push({ line: lineOf(from), from, to: from + length, text: said, ...(mild ? { mild } : {}) });

  const tokens: Token[] = [];
  let at = 0;
  for (const p of pieces(text, language)) {
    if (p.kind === "bad") {
      tell(at, p.text.length, t("Tekst w cudzysłowie nie ma końca"));
      tokens.push({ text: p.text, kind: "text", at });
    } else if (p.kind === "local" || p.kind === "global") {
      if (!p.text.includes("~") && unknown(p.text, scope)) tell(at, p.text.length, p.kind === "local" ? t("W interfejsie nie ma {0}", p.text) : t("W projekcie nie ma {0}", p.text), p.kind === "global");
      tokens.push({ text: p.text, kind: p.kind, at });
    } else if (p.kind === "") {
      for (const m of p.text.matchAll(/[A-Za-z_]\w*|:=|\+=|-=|\*=|\/=|=>|<>|<=|>=|\S/g)) tokens.push({ text: m[0], kind: /^\w/.test(m[0]) ? "name" : "sign", at: at + m.index });
    } else if (p.kind !== "comment") tokens.push({ text: p.kind === "word" ? p.text.toUpperCase() : p.text, kind: p.kind, at });
    else if (language === "SCL" && /^(\(\*|\/\*)/.test(p.text) && !/(\*\)|\*\/)$/.test(p.text)) tell(at, 2, t("Komentarz nie ma końca"));
    at += p.text.length;
  }
  if (language === "SCL") {
    scl(tokens, tell, lineOf);
    checkTypes(tokens, scope, tell);
    checkCalls(withoutRegions(tokens, lineOf), scope, tell);
  }
  else stl(text, starts, tell);
  return faults.sort((a, b) => a.from - b.from);
}

/** The name of a region goes to the end of its line and is no code. */
function withoutRegions(tokens: Token[], lineOf: (at: number) => number): Token[] {
  let line = 0;
  return tokens.filter((token) => {
    if (token.kind === "word" && token.text === "REGION") line = lineOf(token.at);
    return lineOf(token.at) !== line;
  });
}

type Tell = (from: number, length: number, said: string, mild?: boolean) => void;
const ENDS: Record<string, string> = { IF: "END_IF", CASE: "END_CASE", FOR: "END_FOR", WHILE: "END_WHILE", REPEAT: "END_REPEAT", REGION: "END_REGION" };
const NEEDS: Record<string, string> = { IF: "THEN", ELSIF: "THEN", CASE: "OF", FOR: "DO", WHILE: "DO" };

function scl(tokens: Token[], tell: Tell, lineOf: (at: number) => number) {
  const stack: Token[] = [];
  let brackets: Token[] = [];
  let waits: { word: string; from: Token } | null = null;
  /** The first token of a statement. */
  let first = true;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]!;
    const next = tokens[i + 1];
    const { text } = token;
    if (token.kind === "word") {
      if (text === "REGION") {
        stack.push(token);
        // Its name goes to the end of the line and is no code.
        while (tokens[i + 1] && lineOf(token.at) === lineOf(tokens[i + 1]!.at)) i += 1;
        first = true;
        continue;
      }
      if (waits && text === waits.word) waits = null;
      else if (waits && (text in ENDS || text.startsWith("END_") || text === "ELSE")) {
        tell(waits.from.at, waits.from.text.length, t("Po {0} brakuje {1}", waits.from.text, waits.word));
        waits = null;
      }
      if (text in NEEDS) waits = { word: NEEDS[text]!, from: token };
      if (text in ENDS) stack.push(token);
      else if (text.startsWith("END_")) {
        const open = stack.pop();
        if (!open) tell(token.at, text.length, t("{0} nie ma początku", text));
        else if (ENDS[open.text] !== text) {
          tell(token.at, text.length, t("Tu powinno być {0}, bo otwarte jest {1}", ENDS[open.text]!, open.text));
          // One word is missing: what is around it may be right.
          if (stack.some((s) => ENDS[s.text] === text)) while (stack.length && ENDS[stack.pop()!.text] !== text);
        }
        if (text !== "END_REGION" && next && next.text !== ";" && !next.text.startsWith("END_")) tell(token.at, text.length, t("Po {0} brakuje średnika", text));
      }
      first = ["THEN", "ELSE", "DO", "OF", "REPEAT"].includes(text);
      if (text.startsWith("END_") || text === "UNTIL") first = false;
      continue;
    }
    if (text === "(" || text === "[") brackets.push(token);
    else if (text === ")" || text === "]") {
      const open = brackets.pop();
      if (!open || (open.text === "(") !== (text === ")")) tell(token.at, 1, t("Nawias bez pary"));
    } else if (text === ";") {
      for (const open of brackets) tell(open.at, 1, t("Nawias bez pary"));
      if (waits) tell(waits.from.at, waits.from.text.length, t("Po {0} brakuje {1}", waits.from.text, waits.word));
      brackets = [];
      waits = null;
      first = true;
      continue;
    } else if (token.kind === "sign" && /[{}!?@\\~`$]/.test(text)) tell(token.at, text.length, t("Ten znak nic tu nie znaczy"));
    if (first && !brackets.length && token.kind === "name" && next && [":=", "+=", "-=", "*=", "/=", ".", "["].includes(next.text)) tell(token.at, text.length, t("Brakuje # albo cudzysłowu przy nazwie {0}", text));
    // A value of CASE has its statements behind the colon.
    first = text === ":";
  }
  for (const open of brackets) tell(open.at, 1, t("Nawias bez pary"));
  if (waits) tell(waits.from.at, waits.from.text.length, t("Po {0} brakuje {1}", waits.from.text, waits.word));
  for (const open of stack) tell(open.at, open.text.length, t("{0} nie ma końca: brakuje {1}", open.text, ENDS[open.text]!));
}
function stl(text: string, starts: number[], tell: Tell) {
  const lines = text.split("\n");
  const labels = new Map<string, number>();
  const jumps: { label: string; at: number; length: number }[] = [];
  const open: number[] = [];
  let call = false;
  for (const [i, whole] of lines.entries()) {
    const start = starts[i]!;
    const line = pieces(whole, "STL").map((p) => (p.kind === "comment" ? "" : p.text)).join("").trimEnd();
    if (!line.trim()) continue;
    if (call && /^\s*("[^"]*"|[\p{L}_][\p{L}\d_]*)\s*:=/u.test(line)) continue;
    const m = STL_LINE.exec(line)!;
    if (m[2]) {
      const name = m[2].toLowerCase();
      if (labels.has(name)) tell(start + m[1]!.length, m[2].length, t("Etykieta {0} jest już wyżej", m[2]));
      labels.set(name, i);
    }
    const op = m[5] ?? "";
    call = op.toUpperCase() === "CALL";
    const from = start + m[0].length - op.length;
    const known = STL().get(op.toUpperCase());
    const rest = line.slice(m[0].length).trim();
    if (!op) {
      if (rest) tell(start + m[0].length, line.length - m[0].length, t("Najpierw instrukcja, na przykład A, L albo ="));
      continue;
    }
    if (!known) {
      tell(from, op.length, t("Nieznana instrukcja {0}", op));
      continue;
    }
    const [arg] = known;
    const place = start + line.indexOf(rest, m[0].length);
    if (["bit", "value", "db", "call", "label"].includes(arg) && !rest) tell(from, op.length, t("Po {0} brakuje zmiennej", op));
    else if (arg === "none" && rest) tell(place, rest.length, t("Po {0} nic nie stoi", op));
    else if (arg === "label") jumps.push({ label: rest, at: place, length: rest.length });
    else if (rest && ["bit", "bit?", "value", "value?"].includes(arg) && !/^([#"%'\d+-]|\w+#|AR[12]\b|DB|DI|L[BWD]?[ \d[]|STW|[TCZ] ?\d|P#|B#|\[)/i.test(rest)) tell(place, rest.length, t("Brakuje # albo cudzysłowu przy nazwie {0}", rest));
    if (op.endsWith("(")) open.push(from);
    else if (op === ")" && open.pop() === undefined) tell(from, 1, t("Nawias bez pary"));
  }
  for (const at of open) tell(at, 1, t("Nawias bez pary"));
  for (const j of jumps) if (!labels.has(j.label.toLowerCase())) tell(j.at, j.length, t("W tej sieci nie ma etykiety {0}", j.label));
}
