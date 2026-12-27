/** One sentence about what an instruction does, for the properties dialog. */
import type { CmpOp, LadderElement, MathOp } from "../../../shared/lib/types";

export const TYPE_HELP: Record<LadderElement["type"], string> = {
  contact_no: "Przewodzi, gdy bit ma wartość 1.",
  contact_nc: "Przewodzi, gdy bit ma wartość 0.",
  contact_rising: "Przewodzi przez jeden cykl, gdy bit zmienia się z 0 na 1.",
  contact_falling: "Przewodzi przez jeden cykl, gdy bit zmienia się z 1 na 0.",
  coil: "Bit ma wartość 1, dopóki sieć przewodzi.",
  coil_negated: "Bit ma wartość 0, dopóki sieć przewodzi.",
  coil_set: "Ustawia bit na 1. Bit zostaje, aż skasuje go RESET.",
  coil_reset: "Ustawia bit na 0. Bit zostaje, aż ustawi go SET.",
  ton: "Wyjście załącza się, gdy wejście jest aktywne przez czas PT.",
  tof: "Wyjście wyłącza się po czasie PT od zaniku wejścia.",
  rto: "Sumuje czas pracy wejścia. Zlicza dalej po przerwie, aż skasuje go R.",
  ctu: "Dodaje 1 przy każdym zboczu wejścia. Q załącza się, gdy CV osiągnie PV.",
  ctd: "LD wczytuje PV do CV. Każde zbocze wejścia odejmuje 1; Q załącza się przy 0.",
  math: "Liczy OUT z dwóch rejestrów, gdy sieć przewodzi.",
  move: "Przepisuje wartość rejestru IN do OUT, gdy sieć przewodzi.",
  compare: "Przewodzi, gdy porównanie dwóch rejestrów jest prawdziwe.",
  wire: "Połączenie bez warunku.",
};

export const MATH_OPS: { op: MathOp; sign: string; name: string }[] = [
  { op: "add", sign: "+", name: "Dodawanie" },
  { op: "sub", sign: "−", name: "Odejmowanie" },
  { op: "mul", sign: "×", name: "Mnożenie" },
  { op: "div", sign: "÷", name: "Dzielenie" },
];

export const COMPARE_OPS: { op: CmpOp; sign: string; name: string }[] = [
  { op: "eq", sign: "=", name: "Równe" },
  { op: "ne", sign: "≠", name: "Różne" },
  { op: "lt", sign: "<", name: "Mniejsze" },
  { op: "le", sign: "≤", name: "Mniejsze lub równe" },
  { op: "gt", sign: ">", name: "Większe" },
  { op: "ge", sign: "≥", name: "Większe lub równe" },
];
