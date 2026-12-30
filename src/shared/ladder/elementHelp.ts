/** One sentence about what an instruction does, for the properties dialog. */
import { perLanguage, t } from "../i18n/index.svelte";
import type { CmpOp, FnOp, LadderElement, MathOp, NumType } from "../types";

export const TYPE_HELP = perLanguage((): Record<LadderElement["type"], string> => ({
  contact_no: t("Przewodzi, gdy bit ma wartość 1."),
  contact_nc: t("Przewodzi, gdy bit ma wartość 0."),
  contact_rising: t("Przewodzi przez jeden cykl, gdy bit zmienia się z 0 na 1."),
  contact_falling: t("Przewodzi przez jeden cykl, gdy bit zmienia się z 1 na 0."),
  coil: t("Bit ma wartość 1, dopóki sieć przewodzi."),
  coil_negated: t("Bit ma wartość 0, dopóki sieć przewodzi."),
  coil_set: t("Ustawia bit na 1. Bit zostaje, aż skasuje go RESET."),
  coil_reset: t("Ustawia bit na 0. Bit zostaje, aż ustawi go SET."),
  ton: t("Wyjście załącza się, gdy wejście jest aktywne przez czas PT."),
  tof: t("Wyjście wyłącza się po czasie PT od zaniku wejścia."),
  rto: t("Sumuje czas pracy wejścia. Zlicza dalej po przerwie, aż skasuje go R."),
  tp: t("Zbocze wejścia daje impuls o długości PT. Dalsze zmiany wejścia go nie skracają ani nie wydłużają."),
  ctu: t("Dodaje 1 przy każdym zboczu wejścia. Q załącza się, gdy CV osiągnie PV."),
  ctd: t("LD wczytuje PV do CV. Każde zbocze wejścia odejmuje 1; Q załącza się przy 0 i niżej."),
  ctud: t("Zasilanie dodaje 1, zbocze CD odejmuje 1. R zeruje, LD wczytuje PV. QU: CV osiągnęło PV, QD: CV wynosi 0 lub mniej."),
  math: t("Liczy OUT z dwóch rejestrów, gdy sieć przewodzi."),
  move: t("Przepisuje wartość rejestru IN do OUT, gdy sieć przewodzi."),
  convert: t("Zapisuje liczbę z IN w innym typie w OUT. Ułamek zaokrągla do najbliższej całkowitej, połówkę do parzystej."),
  compare: t("Przewodzi, gdy porównanie dwóch rejestrów jest prawdziwe."),
  edge: t("Przewodzi przez jeden cykl, gdy zasilanie przed nim się pojawia (P_TRIG) albo zanika (N_TRIG). Nie potrzebuje adresu."),
  bistable: t("Trzyma bit Q. SR: zasilanie ustawia, R1 kasuje i wygrywa. RS: zasilanie kasuje, S1 ustawia i wygrywa. Dalej przewodzi, gdy Q = 1."),
  function: t("LIMIT trzyma wartość w granicach, SEL i MUX wybierają wejście, NORM_X zamienia zakres na 0,0–1,0, a SCALE_X 0,0–1,0 na zakres."),
  wire: t("Połączenie bez warunku."),
}));

export const MATH_OPS = perLanguage((): { op: MathOp; sign: string; name: string }[] => [
  { op: "add", sign: "+", name: t("Dodawanie") },
  { op: "sub", sign: "−", name: t("Odejmowanie") },
  { op: "mul", sign: "×", name: t("Mnożenie") },
  { op: "div", sign: "÷", name: t("Dzielenie") },
  { op: "mod", sign: "MOD", name: t("Reszta z dzielenia") },
  { op: "min", sign: "MIN", name: t("Mniejsza z dwóch") },
  { op: "max", sign: "MAX", name: t("Większa z dwóch") },
  { op: "and", sign: "AND", name: t("Iloczyn bitów") },
  { op: "or", sign: "OR", name: t("Suma bitów") },
  { op: "xor", sign: "XOR", name: t("Różnica bitów") },
  { op: "shl", sign: "SHL", name: t("Przesunięcie bitów w lewo o IN2 miejsc") },
  { op: "shr", sign: "SHR", name: t("Przesunięcie bitów w prawo o IN2 miejsc") },
  { op: "rol", sign: "ROL", name: t("Obrót bitów w lewo o IN2 miejsc") },
  { op: "ror", sign: "ROR", name: t("Obrót bitów w prawo o IN2 miejsc") },
]);

export const COMPARE_OPS = perLanguage((): { op: CmpOp; sign: string; name: string }[] => [
  { op: "eq", sign: "=", name: t("Równe") },
  { op: "ne", sign: "≠", name: t("Różne") },
  { op: "lt", sign: "<", name: t("Mniejsze") },
  { op: "le", sign: "≤", name: t("Mniejsze lub równe") },
  { op: "gt", sign: ">", name: t("Większe") },
  { op: "ge", sign: "≥", name: t("Większe lub równe") },
]);

const FN_OPS = perLanguage((): { op: FnOp; sign: string; name: string }[] => [
  { op: "limit", sign: "LIMIT", name: t("Wartość w granicach od MN do MX") },
  { op: "sel", sign: "SEL", name: t("Jedno z dwóch wejść, wybiera bit") },
  { op: "mux", sign: "MUX", name: t("Jedno z wejść, wybiera numer") },
  { op: "norm_x", sign: "NORM_X", name: t("Zakres na liczbę od 0,0 do 1,0") },
  { op: "scale_x", sign: "SCALE_X", name: t("Liczba od 0,0 do 1,0 na zakres") },
]);
const EDGE_OPS = perLanguage((): { op: string; sign: string; name: string }[] => [
  { op: "p", sign: "P_TRIG", name: t("Zasilanie się pojawia") },
  { op: "n", sign: "N_TRIG", name: t("Zasilanie zanika") },
]);
const BISTABLE_OPS = perLanguage((): { op: string; sign: string; name: string }[] => [
  { op: "sr", sign: "SR", name: t("Kasowanie wygrywa") },
  { op: "rs", sign: "RS", name: t("Ustawianie wygrywa") },
]);

/** What a box can do instead, for those that have a choice. */
export function opsOf(type: LadderElement["type"]): { op: string; sign: string; name: string }[] {
  const all: Partial<Record<LadderElement["type"], () => { op: string; sign: string; name: string }[]>> = {
    math: MATH_OPS,
    compare: COMPARE_OPS,
    function: FN_OPS,
    edge: EDGE_OPS,
    bistable: BISTABLE_OPS,
  };
  return all[type]?.() ?? [];
}

export const NUM_TYPE_HELP = perLanguage((): Record<NumType, string> => ({
  word: t("WORD: 0 do 65535, jeden rejestr"),
  int: t("INT: −32768 do 32767, jeden rejestr"),
  d_int: t("DINT: 32 bity ze znakiem, dwa rejestry"),
  real: t("REAL: liczba z ułamkiem, dwa rejestry"),
}));
