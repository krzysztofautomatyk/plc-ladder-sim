/** The instructions of LAD and FBD that the simulator runs: their pins, types and places in the catalogue. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";
import type { MirrorPart } from "../../../shared/types/mirror";

export interface Instruction {
  /** The name in the file of TIA Portal. */
  name: string;
  title: string;
  /** What it does, in a few words. */
  about: string;
  group: string;
  /** Pins as they are written: the first of each side takes the current. */
  ins: string[];
  outs: string[];
  choices?: [string, string][];
  /** The types that can be chosen, the usual ones first. */
  types?: string[];
  /** It needs an instance above it. */
  instance?: string;
  /** Only in this language. */
  only?: "LAD" | "FBD";
  card?: number;
  negated?: string[];
  /** The pin that can be repeated: `in` for `in1`, `in2`…, `out` for `out1`… */
  more?: "in" | "out";
  /** Pins that may stay empty. */
  free?: string[];
  /** One of these can take the place of another without losing an operand. */
  kin?: string;
}

const INTS = ["Int", "DInt", "UInt", "UDInt", "SInt", "USInt"];
const NUMBERS = [...INTS, "Real", "LReal"];
const WORDS = ["Word", "DWord", "Byte"];
const FLOATS = ["Real", "LReal"];
const source = (type: string): [string, string][] => [["SrcType", type]];
const both = (from: string, to: string): [string, string][] => [["SrcType", from], ["DestType", to]];

/** Coils, jumps and the conditions of GRAPH: what stands at the end of a rung. */
const COILS = ["Coil", "NegCoil", "SCoil", "RCoil", "PCoil", "NCoil", "Jump", "JumpNot", "Return", "RtCoil", "PtCoil", "TrCoil", "SvCoil", "IlCoil", "Sp", "Se", "Sd", "Ss", "Sf"];
const CONTACTS = ["Contact", "PContact", "NContact", "Not"];
export const COMPARES = ["Eq", "Ne", "Gt", "Ge", "Lt", "Le", "InRange", "OutRange"];
export const isCoil = (part: { name: string; call?: string }) => !part.call && COILS.includes(part.name);
export const isContact = (part: { name: string; call?: string }) => !part.call && CONTACTS.includes(part.name);
export const isGate = (part: { name: string; call?: string }) => !part.call && ["A", "O", "X"].includes(part.name);

export const INSTRUCTIONS = perLanguage((): Instruction[] => {
  const bits = t("Operacje logiczne na bitach");
  const time = t("Operacje czasowe");
  const count = t("Operacje licznikowe");
  const comparing = t("Operacje porównania");
  const maths = t("Funkcje matematyczne");
  const moving = t("Przesyłanie");
  const converting = t("Konwersje");
  const program = t("Sterowanie programem");
  const words = t("Operacje na słowach");
  const shifting = t("Przesuwanie i rotacja");

  const gate = (name: string, title: string, about: string): Instruction => ({ name, title, about, group: bits, ins: [], outs: ["out"], card: 2, more: "in", only: "FBD", kin: "gate" });
  const coil = (name: string, title: string, about: string, more: string[] = []): Instruction => ({ name, title, about, group: bits, ins: ["in", "operand", ...more], outs: ["out"], kin: more.length ? "edgecoil" : "coil" });
  const timer = (name: string, about: string, ins: string[]): Instruction => ({ name, title: name, about, group: time, ins, outs: ["Q", "ET"], free: ["Q", "ET", "R"], choices: [["time_type", "Time"]], types: ["Time", "LTime"], instance: `${name}_TIME`, kin: "timer" });
  const counter = (name: string, about: string, ins: string[], outs: string[]): Instruction => ({ name, title: name, about, group: count, ins, outs, free: [...outs, "R", "LD", "CD"], choices: [["value_type", "Int"]], types: INTS, instance: `${name}_INT`, kin: "counter" });
  const compare = (name: string, title: string, about: string): Instruction => ({ name, title, about, group: comparing, ins: ["pre", "in1", "in2"], outs: ["out"], choices: source("Int"), types: [...NUMBERS, ...WORDS, "Time", "Char"], kin: "compare" });
  const math = (name: string, about: string, more?: "in"): Instruction => ({ name, title: name.toUpperCase(), about, group: maths, ins: ["en", "in1", "in2"], outs: ["eno", "out"], choices: source("Int"), types: NUMBERS, more, ...(more ? { card: 2 } : {}), kin: "math" });
  const one = (name: string, about: string, type = "Real", types = FLOATS, group = maths): Instruction => ({ name, title: name.toUpperCase(), about, group, ins: ["en", "in"], outs: ["eno", "out"], choices: source(type), types, kin: `one${types.length}` });
  const step = (name: string, about: string): Instruction => ({ name, title: name.toUpperCase(), about, group: maths, ins: ["en", "operand"], outs: ["eno"], choices: source("Int"), types: INTS, kin: "step" });
  const word = (name: string, about: string): Instruction => ({ name, title: name.toUpperCase(), about, group: words, ins: ["en", "in1", "in2"], outs: ["eno", "out"], choices: source("Word"), types: WORDS, card: 2, more: "in", kin: "word" });
  const shift = (name: string, title: string, about: string): Instruction => ({ name, title, about, group: shifting, ins: ["en", "in", "n"], outs: ["eno", "out"], choices: source("Word"), types: [...WORDS, ...INTS], kin: "shift" });
  const cells = (name: string, title: string, about: string): Instruction => ({ name, title, about, group: moving, ins: ["en", "in", "count"], outs: ["eno", "out"], kin: "cells" });
  const turned = (name: string, about: string): Instruction => ({ name, title: name.toUpperCase(), about, group: converting, ins: ["en", "in"], outs: ["eno", "out"], choices: both("Real", "DInt"), types: NUMBERS, kin: "round" });

  return [
    { name: "Contact", title: t("Styk zwierny"), about: t("Przewodzi, gdy bit ma 1"), group: bits, ins: ["in", "operand"], outs: ["out"], only: "LAD", kin: "contact" },
    { name: "Contact", title: t("Styk rozwierny"), about: t("Przewodzi, gdy bit ma 0"), group: bits, ins: ["in", "operand"], outs: ["out"], only: "LAD", negated: ["operand"], kin: "contact" },
    { name: "Not", title: "NOT", about: t("Odwraca wynik logiczny"), group: bits, ins: ["in"], outs: ["out"], only: "LAD" },
    gate("A", t("& (AND)"), t("1, gdy wszystkie wejścia mają 1")),
    gate("O", t(">=1 (OR)"), t("1, gdy choć jedno wejście ma 1")),
    gate("X", t("X (XOR)"), t("1, gdy nieparzysta liczba wejść ma 1")),
    coil("Coil", t("Przypisanie ( )"), t("Bit dostaje wynik logiczny")),
    coil("NegCoil", t("Przypisanie z negacją (/)"), t("Bit dostaje odwrócony wynik")),
    coil("SCoil", t("Ustaw (S)"), t("Ustawia bit i zostawia go na 1")),
    coil("RCoil", t("Kasuj (R)"), t("Kasuje bit i zostawia go na 0")),
    { name: "Sr", title: "SR", about: t("Przerzutnik, wygrywa kasowanie"), group: bits, ins: ["s", "r1", "operand"], outs: ["q"], free: ["q"] },
    { name: "Rs", title: "RS", about: t("Przerzutnik, wygrywa ustawienie"), group: bits, ins: ["r", "s1", "operand"], outs: ["q"], free: ["q"] },
    { name: "PContact", title: t("Styk zbocza narastającego |P|"), about: t("1 przez jeden cykl, gdy bit rośnie"), group: bits, ins: ["pre", "operand", "bit"], outs: ["out"], only: "LAD", kin: "edgecontact" },
    { name: "NContact", title: t("Styk zbocza opadającego |N|"), about: t("1 przez jeden cykl, gdy bit spada"), group: bits, ins: ["pre", "operand", "bit"], outs: ["out"], only: "LAD", kin: "edgecontact" },
    coil("PCoil", t("Cewka zbocza narastającego (P)"), t("Bit ma 1 przez jeden cykl po 0 → 1"), ["bit"]),
    coil("NCoil", t("Cewka zbocza opadającego (N)"), t("Bit ma 1 przez jeden cykl po 1 → 0"), ["bit"]),
    { name: "PBox", title: "P_TRIG", about: t("Zbocze narastające wyniku logicznego"), group: bits, ins: ["in", "bit"], outs: ["out"], kin: "trig" },
    { name: "NBox", title: "N_TRIG", about: t("Zbocze opadające wyniku logicznego"), group: bits, ins: ["in", "bit"], outs: ["out"], kin: "trig" },
    timer("TON", t("Opóźnione załączenie"), ["IN", "PT"]),
    timer("TOF", t("Opóźnione wyłączenie"), ["IN", "PT"]),
    timer("TP", t("Impuls"), ["IN", "PT"]),
    timer("TONR", t("Zliczanie czasu z pamięcią"), ["IN", "R", "PT"]),
    counter("CTU", t("Licznik w górę"), ["CU", "R", "PV"], ["Q", "CV"]),
    counter("CTD", t("Licznik w dół"), ["CD", "LD", "PV"], ["Q", "CV"]),
    counter("CTUD", t("Licznik w górę i w dół"), ["CU", "CD", "R", "LD", "PV"], ["QU", "QD", "CV"]),
    compare("Eq", "==", t("Równe")),
    compare("Ne", "<>", t("Różne")),
    compare("Ge", ">=", t("Większe lub równe")),
    compare("Le", "<=", t("Mniejsze lub równe")),
    compare("Gt", ">", t("Większe")),
    compare("Lt", "<", t("Mniejsze")),
    { name: "InRange", title: "IN_RANGE", about: t("Wartość w zakresie"), group: comparing, ins: ["pre", "min", "in", "max"], outs: ["out"], choices: source("Int"), types: NUMBERS, kin: "range" },
    { name: "OutRange", title: "OUT_RANGE", about: t("Wartość poza zakresem"), group: comparing, ins: ["pre", "min", "in", "max"], outs: ["out"], choices: source("Int"), types: NUMBERS, kin: "range" },
    math("Add", t("Dodawanie"), "in"),
    math("Sub", t("Odejmowanie")),
    math("Mul", t("Mnożenie"), "in"),
    math("Div", t("Dzielenie")),
    math("Mod", t("Reszta z dzielenia")),
    one("Neg", t("Zmiana znaku"), "Int", NUMBERS),
    one("Abs", t("Wartość bezwzględna"), "Int", NUMBERS),
    step("Inc", t("Zwiększ o 1")),
    step("Dec", t("Zmniejsz o 1")),
    math("Min", t("Najmniejsza z wartości"), "in"),
    math("Max", t("Największa z wartości"), "in"),
    { name: "Limit", title: "LIMIT", about: t("Ogranicza wartość do zakresu"), group: maths, ins: ["en", "mn", "in", "mx"], outs: ["eno", "out"], choices: source("Int"), types: NUMBERS },
    one("Sqr", t("Kwadrat")),
    one("Sqrt", t("Pierwiastek kwadratowy")),
    one("Ln", t("Logarytm naturalny")),
    one("Exp", t("Liczba e do potęgi")),
    one("Sin", "Sinus"),
    one("Cos", "Cosinus"),
    one("Tan", "Tangens"),
    one("Asin", "Arcus sinus"),
    one("Acos", "Arcus cosinus"),
    one("Atan", "Arcus tangens"),
    one("Frac", t("Część ułamkowa")),
    { name: "Expt", title: "EXPT", about: t("Potęga: IN1 do potęgi IN2"), group: maths, ins: ["en", "in1", "in2"], outs: ["eno", "out"], choices: source("Real"), types: FLOATS },
    { name: "Move", title: "MOVE", about: t("Kopiuje wartość"), group: moving, ins: ["en", "in"], outs: ["eno", "out1"], card: 1, more: "out" },
    { name: "Swap", title: "SWAP", about: t("Zamienia kolejność bajtów"), group: moving, ins: ["en", "in"], outs: ["eno", "out"], choices: source("Word"), types: ["Word", "DWord"] },
    cells("MoveBlockI", "MOVE_BLK", t("Kopiuje kolejne elementy tablicy")),
    cells("MoveBlockU", "UMOVE_BLK", t("Kopiuje elementy tablicy bez przerwania")),
    cells("FillBlockI", "FILL_BLK", t("Wypełnia elementy tablicy jedną wartością")),
    cells("FillBlockU", "UFILL_BLK", t("Wypełnia elementy tablicy bez przerwania")),
    { name: "Convert", title: "CONV", about: t("Zmienia typ wartości"), group: converting, ins: ["en", "in"], outs: ["eno", "out"], choices: both("Int", "DInt"), types: [...NUMBERS, ...WORDS, "Char"] },
    turned("Round", t("Zaokrągla")),
    turned("Trunc", t("Obcina część ułamkową")),
    turned("Ceil", t("Zaokrągla w górę")),
    turned("Floor", t("Zaokrągla w dół")),
    { name: "Norm_X", title: "NORM_X", about: t("Zakres na 0.0 … 1.0"), group: converting, ins: ["en", "min", "value", "max"], outs: ["eno", "out"], choices: both("Int", "Real"), types: NUMBERS },
    { name: "Scale_X", title: "SCALE_X", about: t("0.0 … 1.0 na zakres"), group: converting, ins: ["en", "min", "value", "max"], outs: ["eno", "out"], choices: both("Real", "Int"), types: NUMBERS },
    { name: "Jump", title: "JMP", about: t("Skok, gdy wynik ma 1"), group: program, ins: ["in", "label"], outs: [], kin: "jump" },
    { name: "JumpNot", title: "JMPN", about: t("Skok, gdy wynik ma 0"), group: program, ins: ["in", "label"], outs: [], kin: "jump" },
    { name: "Return", title: "RET", about: t("Kończy blok, gdy wynik ma 1"), group: program, ins: ["in"], outs: [] },
    word("And", t("AND bit po bicie")),
    word("Or", t("OR bit po bicie")),
    word("Xor", t("XOR bit po bicie")),
    one("Inv", t("Odwraca wszystkie bity"), "Word", [...WORDS, ...INTS], words),
    { name: "Sel", title: "SEL", about: t("Wybiera jedną z dwóch wartości"), group: words, ins: ["en", "g", "in0", "in1"], outs: ["eno", "out"], choices: source("Int"), types: [...NUMBERS, ...WORDS] },
    { name: "Mux", title: "MUX", about: t("Wybiera wartość o numerze K"), group: words, ins: ["en", "k", "in0", "in1", "inelse"], outs: ["eno", "out"], free: ["inelse"], card: 2, choices: source("Int"), types: [...NUMBERS, ...WORDS] },
    shift("Shl", "SHL", t("Przesunięcie w lewo")),
    shift("Shr", "SHR", t("Przesunięcie w prawo")),
    shift("Rol", "ROL", t("Obrót w lewo")),
    shift("Ror", "ROR", t("Obrót w prawo")),
  ];
});

export const known = (part: { name: string; call?: string }): Instruction | undefined => (part.call ? undefined : INSTRUCTIONS().find((i) => i.name === part.name));

/** The input that the current of the rung goes into. */
export function powerIn(part: MirrorPart, wired: string[] = []): string {
  const names = part.call ? ["en"] : COMPARES.includes(part.name) ? ["pre"] : [known(part)?.ins[0] ?? "", "pre", "en", "in"];
  for (const name of names) {
    const own = wired.find((w) => w.toLowerCase() === name.toLowerCase());
    if (name && own) return own;
  }
  return names.find(Boolean) ?? "en";
}

/** The output that the rung goes on from. */
export function powerOut(part: MirrorPart): string {
  if (part.call) return "eno";
  return known(part)?.outs[0] ?? (isCoil(part) ? "out" : "eno");
}

/** Whether a current can go on behind it. */
export const goesOn = (part: MirrorPart) => !["Jump", "JumpNot", "Return", "TrCoil", "SvCoil", "IlCoil"].includes(part.name) || !!part.call;

const BITS = /^(in|out|pre|en|eno|q|qu|qd|s|s1|r|r1|cu|cd|ld|clk|g)$/i;

/** The type of what stands at a pin, as far as it is known: `Bool`, `Int`, `Time`, `label`… */
export function pinType(part: MirrorPart, pin: string): string {
  if (part.call) return /^(en|eno)$/i.test(pin) ? "Bool" : (part.pins?.find(([n]) => n === pin)?.[2] ?? "");
  if (pin === "bit") return "Bool";
  if (pin === "label") return "label";
  const what = known(part);
  const choice = (key: string) => part.choices?.find(([k]) => k === key)?.[1];
  if (pin === "operand") return ["Inc", "Dec"].includes(part.name) ? (choice("SrcType") ?? "") : "Bool";
  if (isGate(part) || isCoil(part) || isContact(part)) return "Bool";
  if (/^(pt|et)$/i.test(pin)) return choice("time_type") ?? "Time";
  if (/^(pv|cv)$/i.test(pin)) return choice("value_type") ?? "Int";
  if (what?.instance || ["Sr", "Rs", "PBox", "NBox"].includes(part.name)) return "Bool";
  if (/^(en|eno|pre|g)$/i.test(pin) || (COMPARES.includes(part.name) && pin === "out")) return "Bool";
  if (part.name === "Move") return "";
  if (pin === "n") return "UInt";
  if (pin === "k") return part.name === "Mux" ? "Int" : "";
  if (pin === "count") return "UDInt";
  if (/^out/i.test(pin)) return choice("DestType") ?? (part.name === "Scale_X" ? "" : (choice("SrcType") ?? ""));
  if (part.name === "Scale_X" && pin !== "value") return choice("DestType") ?? "";
  if (part.name === "Norm_X" || part.name === "Scale_X" || what) return choice("SrcType") ?? "";
  return BITS.test(pin) ? "Bool" : "";
}

/** Whether the box can not do without something at this pin. */
export function needed(part: MirrorPart, pin: string): boolean {
  if (/^(en|eno|pre)$/i.test(pin)) return false;
  if (part.call) return part.call === "FC" || part.pins?.find(([n]) => n === pin)?.[1] === "InOut";
  const what = known(part);
  if (!what) return false;
  if (["TrCoil", "SvCoil", "IlCoil"].includes(part.name)) return false;
  if (what.free?.includes(pin)) return false;
  // Where the current comes from is a wire, and a result may go on as one.
  if (pin === powerOut(part)) return false;
  return true;
}

/** The pins of a part as its instruction has them, with the repeated ones. */
export function pinsOf(part: MirrorPart): { ins: string[]; outs: string[] } {
  if (part.call) {
    const of = (...sections: string[]) => (part.pins ?? []).filter(([, s]) => sections.includes(s)).map(([n]) => n);
    return { ins: ["en", ...of("Input", "InOut")], outs: ["eno", ...of("Output", "Return")] };
  }
  const what = known(part);
  if (!what) return { ins: [], outs: [] };
  const extra = (side: "in" | "out", all: string[]) => {
    if (what.more !== side) return all;
    const count = part.card ?? what.card ?? all.filter((n) => /\d$/.test(n)).length;
    return [...all.filter((n) => !/\d$/.test(n) || !n.startsWith(side)), ...Array.from({ length: count }, (_, i) => `${side}${i + 1}`)];
  };
  return { ins: extra("in", what.ins), outs: extra("out", what.outs) };
}
