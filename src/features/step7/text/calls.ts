/** What stands between the names of SCL while one types: functions that do not exist, missing signs and values. */
import { t } from "../../../shared/i18n/index.svelte";
import type { Scope } from "../model/operands";
import { funOf, meant, standing } from "./functions";
import type { Token } from "./types";

type Tell = (from: number, length: number, said: string, mild?: boolean) => void;

const GIVES = new Set([":=", "+=", "-=", "*=", "/="]);
/** Words that are a value. */
const VALUES = new Set(["TRUE", "FALSE", "ENO"]);
/** After these a statement begins. */
const BEGINS = new Set(["THEN", "ELSE", "DO", "REPEAT", ";"]);

const isValue = (token: Token | undefined) => !!token && (["local", "global", "number", "text", "name"].includes(token.kind) || VALUES.has(token.text));

export function checkCalls(tokens: Token[], scope: Scope, tell: Tell) {
  const say = (token: Token, said: string, mild = false) => tell(token.at, token.text.length, said, mild);
  const own = new Set(scope.local.map((m) => m.name.toLowerCase()));
  /** For each open bracket the function that it belongs to. */
  const calls: string[] = [];
  let begins = true;
  /** Between IF and THEN and the like; that the second one is missing is told already. */
  let condition = false;
  for (let i = 0; i < tokens.length; i++) {
    const [before, token, next] = [tokens[i - 1], tokens[i]!, tokens[i + 1]];
    const { text } = token;
    if (text === "(") calls.push(before?.kind === "name" ? before.text.toUpperCase() : "");
    else if (text === ")") calls.pop();
    if (token.kind === "word") condition = /^(IF|ELSIF|WHILE|FOR|CASE)$/.test(text) || (condition && !/^(THEN|DO|OF)$/.test(text));
    // Two values without a sign between them. What follows a bracket with an index is part of the name before it.
    if (isValue(token) && (isValue(before) || before?.text === ")") && !(before!.kind === "name" && standing(before!.text) === "unknown") && !(condition && next?.text === ":=")) {
      say(token, t("Przed {0} brakuje średnika albo znaku działania", text));
    } else if (token.kind === "name") {
      if (next?.text === "(") func(token, i);
      else if (![":=", "=>", ":", ".", "["].includes(next?.text ?? "") && ![".", "%", "~", "]", "GOTO"].includes(before?.text ?? "") && !own.has(text.toLowerCase()) && !named(text, calls)) {
        const like = meant(text);
        say(token, like && like.toUpperCase() === text.toUpperCase() ? t("Po {0} brakuje nawiasu z parametrami", text) : t("Nieznana nazwa {0}. Zmienna potrzebuje # albo cudzysłowu", text));
      }
    }
    if ((GIVES.has(text) || text === "=>") && (!next || [";", ",", ")"].includes(next.text) || /^END_|^(THEN|DO|OF|ELSE)$/.test(next.text))) say(token, t("Po {0} brakuje wartości", text));
    if (begins && (token.kind === "local" || token.kind === "global")) {
      if (next?.text === "=") say(next, t("Do przypisania służy :=, a = porównuje"));
      else if (next?.text === ";" || !next) say(token, t("Sama nazwa {0} nic nie robi", text));
    }
    begins = !calls.length && BEGINS.has(text);
  }

  function func(token: Token, i: number) {
    const { text } = token;
    const known = standing(text);
    if (known === "unknown") {
      const like = meant(text);
      return say(token, like ? t("Nie ma funkcji {0}. Może chodziło o {1}?", text, like) : t("Nie ma funkcji {0}", text));
    }
    if (known === "tia") return say(token, t("Symulator nie wykonuje funkcji {0}", text), true);
    const fun = funOf(text);
    if (!fun) return;
    // The parameters that stand between the brackets.
    const names: string[] = [];
    let [depth, bare, empty] = [0, 0, true];
    for (let k = i + 1; k < tokens.length; k++) {
      const [at, after] = [tokens[k]!, tokens[k + 1]];
      if (at.text === ";") return;
      if (at.text === "(" || at.text === "[") depth += 1;
      else if (at.text === ")" || at.text === "]") depth -= 1;
      if (depth === 0) {
        const wants = fun.params.filter((p) => p !== "…");
        const given = names.length + bare;
        if (given < wants.length) {
          const free = wants.map((p) => p.replace("=>", "")).filter((p) => !names.includes(p.toLowerCase()))[bare];
          if (free) say(token, t("{0}: brakuje parametru {1}", text, free));
        } else if (given > wants.length && !fun.params.includes("…") && !names.some((n) => /^(en|eno|ret_val)$/.test(n))) say(token, t("{0}: za dużo parametrów, potrzeba {1}", text, wants.length));
        return;
      }
      if (depth !== 1) {
        empty = false;
        continue;
      }
      if (at.text === "(" || at.text === ",") {
        empty = after?.text === ")";
        if (!empty && [":=", "=>"].includes(tokens[k + 2]?.text ?? "")) {
          const name = after!.text.toLowerCase();
          if (name !== "en" && name !== "eno") names.push(name);
        } else if (!empty) bare += 1;
      }
    }
  }
}

/** Names that stand for themselves: constants without `#`, types in questions about types, relations. */
const named = (text: string, calls: string[]) => /^(NULL|VOID|EQ|NE|GT|GE|LT|LE)$/i.test(text) || calls.some((c) => standing(c || "?") === "tia") || /^(Bool|S?Int|DInt|LInt|US?Int|UDInt|ULInt|L?Real|[DL]?Word|Byte|L?Time|W?Char|W?String|Array|Struct|Variant)$/i.test(text);
