/** The actions of a step: when, how and what, and what each letter means. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";
import type { MirrorGraph } from "../../../shared/types/mirror";
import { isCoil } from "../model/instructions";

export interface Head {
  interlock: boolean;
  event: string;
  kind: string;
}

export function headOf(text: string): Head {
  const words = text.split(/\s+/).filter((w) => w && !w.includes("(C)"));
  const interlock = text.includes("(C)");
  if (words.length === 1 && /^[A-Z][01]$/i.test(words[0]!)) return { interlock, event: words[0]!.toUpperCase(), kind: "N" };
  return { interlock, event: words.length > 1 ? words[0]!.toUpperCase() : "", kind: (words.at(-1) ?? "N").toUpperCase() };
}
export const headText = ({ interlock, event, kind }: Head) => [interlock ? "-(C)-" : "", event, kind].filter(Boolean).join(" ");

export const EVENTS = perLanguage((): [string, string][] => [
  ["", t("dopóki krok jest aktywny")],
  ["S1", t("krok staje się aktywny")],
  ["S0", t("krok przestaje być aktywny")],
  ["V1", t("pojawia się błąd nadzoru")],
  ["V0", t("błąd nadzoru znika")],
  ["L1", t("znika warunek blokady")],
  ["L0", t("wraca warunek blokady")],
  ["A1", t("komunikat jest potwierdzony")],
]);

interface Kind {
  about: string;
  /** What stands in the last column. */
  hint: string;
  event?: "must" | "never";
  time?: boolean;
}
export const KINDS = perLanguage((): Record<string, Kind> => ({
  N: { about: t("wykonuj, dopóki krok jest aktywny"), hint: t("zmienna Bool, a := b; albo wywołanie bloku") },
  S: { about: t("ustaw"), hint: t("zmienna Bool") },
  R: { about: t("kasuj"), hint: t("zmienna Bool") },
  D: { about: t("załącz z opóźnieniem"), hint: t("zmienna Bool, T#5s"), event: "never", time: true },
  L: { about: t("załącz na ograniczony czas"), hint: t("zmienna Bool, T#5s"), event: "never", time: true },
  ON: { about: t("uaktywnij krok"), hint: t("nazwa kroku"), event: "must" },
  OFF: { about: t("wyłącz krok"), hint: t("nazwa kroku albo S_ALL"), event: "must" },
  TL: { about: t("timer: impuls"), hint: t("timer, T#5s"), event: "must", time: true },
  TD: { about: t("timer: opóźnione załączenie"), hint: t("timer, T#5s"), event: "must", time: true },
  TF: { about: t("timer: opóźnione wyłączenie"), hint: t("timer, T#5s"), event: "never", time: true },
  TR: { about: t("timer: zatrzymaj i zeruj"), hint: t("timer"), event: "must" },
  CS: { about: t("licznik: ustaw"), hint: t("licznik, wartość"), event: "must" },
  CU: { about: t("licznik: w górę"), hint: t("licznik"), event: "must" },
  CD: { about: t("licznik: w dół"), hint: t("licznik"), event: "must" },
  CR: { about: t("licznik: zeruj"), hint: t("licznik"), event: "must" },
}));

/** A condition as one line, for the chart: `#run & !#box`. */
export function conditionText(graph: MirrorGraph | null | undefined): string {
  const coil = graph?.parts.find((p) => isCoil(p) || /^(Tr|Sv|Il)Coil$/.test(p.name));
  if (!graph || !coil) return "";
  const byId = new Map(graph.parts.map((p) => [p.id, p]));
  let left = 60;
  /** Null is power without a condition. */
  const input = (id: number, pin: string): string | null => {
    const part = byId.get(id)!;
    const own = part.reads?.[pin];
    const wire = graph.wires.find(([, , to, into]) => to === id && into === pin);
    const text = own ?? (wire && wire[0] !== 0 ? output(wire[0], wire[1]) : null);
    return text && part.negated?.includes(pin) ? `!${/ /.test(text) ? `(${text})` : text}` : text;
  };
  const output = (id: number, pin: string): string | null => {
    const part = byId.get(id);
    if (!part || left-- < 0) return "…";
    if (part.name === "Contact") {
      const before = input(id, "in");
      const own = `${part.negated?.includes("operand") ? "!" : ""}${part.reads?.operand ?? "?"}`;
      return before ? `${/ \| /.test(before) ? `(${before})` : before} & ${own}` : own;
    }
    if (part.name === "A" || part.name === "O") {
      const pins = Array.from({ length: part.card ?? 2 }, (_, i) => input(id, `in${i + 1}`)).filter((x): x is string => !!x);
      const joined = part.name === "O" ? pins.join(" | ") : pins.map((p) => (/ \| /.test(p) ? `(${p})` : p)).join(" & ");
      return part.negated?.includes(pin) ? `!(${joined})` : joined || null;
    }
    const reads = Object.values(part.reads ?? {}).join(", ");
    return `${part.name}(${reads})`;
  };
  return input(coil.id, "in") ?? "";
}
