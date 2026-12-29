/** One sentence about what an instruction does, for the properties dialog. */
import { perLanguage, t } from "../i18n/index.svelte";
import type { CmpOp, LadderElement, MathOp, NumType } from "../types";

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
  wire: t("Połączenie bez warunku."),
}));

export const MATH_OPS = perLanguage((): { op: MathOp; sign: string; name: string }[] => [
  { op: "add", sign: "+", name: t("Dodawanie") },
  { op: "sub", sign: "−", name: t("Odejmowanie") },
  { op: "mul", sign: "×", name: t("Mnożenie") },
  { op: "div", sign: "÷", name: t("Dzielenie") },
]);

export const COMPARE_OPS = perLanguage((): { op: CmpOp; sign: string; name: string }[] => [
  { op: "eq", sign: "=", name: t("Równe") },
  { op: "ne", sign: "≠", name: t("Różne") },
  { op: "lt", sign: "<", name: t("Mniejsze") },
  { op: "le", sign: "≤", name: t("Mniejsze lub równe") },
  { op: "gt", sign: ">", name: t("Większe") },
  { op: "ge", sign: "≥", name: t("Większe lub równe") },
]);

export const NUM_TYPE_HELP = perLanguage((): Record<NumType, string> => ({
  word: t("WORD: 0 do 65535, jeden rejestr"),
  int: t("INT: −32768 do 32767, jeden rejestr"),
  d_int: t("DINT: 32 bity ze znakiem, dwa rejestry"),
  real: t("REAL: liczba z ułamkiem, dwa rejestry"),
}));
