/** Words for what the simulated CPU reports. */
import type { S7Event, S7State } from "./types";

export const STATES: Record<S7State, string> = { empty: "nie wczytano", stop: "STOP", run: "RUN", pause: "PAUZA", fault: "BŁĄD" };

const ERRORS: Record<string, string> = {
  S7_NOT_LOADED: "Najpierw wczytaj program do symulatora.",
  S7_FAULT: "CPU zatrzymało się na błędzie programu. Zrób restart, a potem uruchom je ponownie.",
  S7_NO_STATE: "Nie ma zapamiętanego stanu.",
  S7_NO_VARIABLE: "Symulator nie zna takiej zmiennej",
  S7_BAD_VALUE: "Ta wartość nie pasuje do typu zmiennej",
  S7_NO_PLACE: "W instalacji nie ma takiego miejsca.",
  S7_NOT_RUNNING: "Sterownik nie pracuje. Uruchom go, a potem ustaw zmienne.",
  S7_NO_SET: "Symulator nie zna tego zestawu zmiennych. Spróbuj jeszcze raz.",
  S7_SET_CHANGED: "Zestaw zmienił się w międzyczasie. Sprawdź go i spróbuj jeszcze raz.",
  S7_SET_PROPOSED: "Zestaw czeka na zatwierdzenie.",
  S7_NO_CPU: "W imporcie nie ma tego sterownika.",
  NO_MIRROR: "Na tym komputerze nie ma danych importu. Zaimportuj projekt jeszcze raz.",
};

export function errorText(error: string | null | undefined): string {
  const [code = "", ...rest] = (error ?? "").split(": ");
  const known = ERRORS[code];
  if (!known) return error || "Nieznany błąd";
  return known.endsWith(".") ? known : `${known}: ${rest.join(": ")}`;
}

export function eventText(e: S7Event): string {
  const more = e.text ? ` (${e.text})` : "";
  switch (e.kind) {
    case "index":
      return `Indeks tablicy poza zakresem${more}`;
    case "pointer":
      return `Wskaźnik prowadzi poza pamięć${more}`;
    case "block":
      return `Nie ma bloku danych${more}`;
    case "depth":
      return `Za głębokie wywołania bloków${more}`;
    case "time":
      return "Cykl nie kończy się: pętla bez końca";
    default:
      return `${e.kind}${more}`;
  }
}

/** Kinds of notes in the order of their weight. */
export const NOTES: [kind: string, title: string, about: string][] = [
  ["code", "Bloki bez kodu", "TIA Portal ich nie wydało. Symulator wywołuje z nich tylko to, co znają odsyłacze, i to bez parametrów."],
  ["instruction", "Nieobsługiwane instrukcje", "To miejsce programu się nie wykonuje, reszta bloku działa."],
  ["structure", "Skoki i kroki", "Symulator nie znalazł celu skoku albo kroku sekwencji."],
  ["text", "Nieczytelny kod", "Tej sieci nie dało się odczytać, więc się nie wykonuje."],
  ["name", "Nieznane parametry", "Wywołanie ma parametr, którego blok nie zna."],
  ["type", "Nieznane typy", "Zmienne tego typu nie mają zawartości."],
  ["stub", "Instrukcje udawane", "Dotyczą sprzętu albo komunikacji. Kończą się od razu, bez błędu i bez danych."],
  ["constant", "Stałe sprzętowe", "Numery sprzętu nadaje TIA Portal. W symulatorze mają wartość 0."],
];
