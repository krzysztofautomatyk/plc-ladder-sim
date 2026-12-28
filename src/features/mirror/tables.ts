/** Words for the tables that the tools of TIA Portal make, and what has changed in them. */
import type { MirrorTable } from "./types";

export const TABLES: Record<string, { title: string; about: string; head: string[] }> = {
  references: {
    title: "Odsyłacze z TIA",
    about: "Każde miejsce, w którym TIA Portal widzi użycie tagu, zmiennej DB, typu albo bloku.",
    head: ["Obiekt", "Adres", "Użyty w", "Miejsce", "Dostęp", "Rodzaj"],
  },
  unused: { title: "Nieużywane według TIA", about: "Obiekty, dla których TIA Portal nie zna żadnego użycia.", head: ["Obiekt", "Typ", "Adres", "Ścieżka"] },
  sums: {
    title: "Sumy kontrolne",
    about: "Odcisk każdego bloku. Ustaw odbiór, a następny odczyt pokaże, co się od niego zmieniło.",
    head: ["Obiekt", "Typ", "Część", "Wartość"],
  },
  safety: {
    title: "Safety",
    about: "Ustawienia, grupy czasowe i sygnatury bloków F. Jednostkę czasu cyklu sprawdź w TIA Portal: Openness jej nie podaje. Bez hasła widać tylko część danych.",
    head: ["Obiekt", "Co", "Wartość"],
  },
  technology: { title: "Obiekty technologiczne", about: "Osie, regulatory PID i inne obiekty z parametrami.", head: ["Obiekt", "Typ", "Parametr", "Wartość"] },
  alarms: { title: "Alarmy sterownika", about: "Teksty alarmów programu we wszystkich językach projektu.", head: [] },
  textlists: { title: "Listy tekstów alarmów", about: "Teksty, które alarmy wstawiają zamiast wartości.", head: [] },
  online: { title: "Różnice ze sterownikiem", about: "Obiekty, które w sterowniku są inne niż w projekcie.", head: ["Obiekt", "Stan", "Ścieżka", "Szczegóły"] },
};

/** Words of Openness in the cells, which are the same in every language of TIA Portal. */
const WORDS: Record<string, string> = {
  ObjectsDifferent: "różny",
  LeftMissing: "tylko w sterowniku",
  RightMissing: "tylko w projekcie",
  CompareIrrelevant: "bez porównania",
  Read: "odczyt",
  Write: "zapis",
  RW: "odczyt i zapis",
  Call: "wywołanie",
  Undefined: "powiązanie",
  Declaration: "deklaracja",
  Multiinstance: "multiinstancja",
  InstanceDB: "DB instancji",
  Open: "otwarcie DB",
  Password: "Hasło programu Safety",
  set: "ustawione",
  "not set": "brak",
  "System version": "Wersja systemu Safety",
  "Change history": "Historia zmian F",
  "Safety mode can be disabled": "Tryb Safety można wyłączyć",
  "Runtime group": "Grupa czasowa F",
  "Maximum cycle time": "Maksymalny czas cyklu (wartość z TIA)",
  "Warn cycle time": "Próg ostrzeżenia czasu cyklu (wartość z TIA)",
  Settings: "Ustawienia",
  on: "włączona",
  off: "wyłączona",
  yes: "tak",
  no: "nie",
  Code: "Kod",
  ProgramCode: "Kod programu",
  Comments: "Komentarze",
  Interface: "Interfejs",
  TextualInterface: "Teksty interfejsu",
  Texts: "Teksty",
  Properties: "Właściwości",
  LibraryType: "Typ z biblioteki",
  Alarms: "Alarmy",
  Supervisions: "Nadzory",
  TechnologyObject: "Obiekt technologiczny",
  Events: "Zdarzenia",
  Software: "Program",
};
/** Only in the columns that hold such words, and never in a name of the project. */
const WORDY: Record<string, number[]> = { references: [4], sums: [2], safety: [1, 2], online: [1] };

export function cell(key: string, column: number, text: string): string {
  if (!WORDY[key]?.includes(column)) return text;
  const signed = text.match(/^(\S+) BlockOfflineSignature$/);
  return signed ? `Sygnatura ${signed[1]}` : (WORDS[text] ?? text);
}

export type State = "same" | "changed" | "added" | "removed";
export interface Compared {
  row: string[];
  state: State;
  /** The value of the base, when it was another one. */
  was: string;
}

/** The rows beside those of the base: the last cell is the value, those before are the key. */
export function sinceBase(table: Pick<MirrorTable, "rows" | "base">): Compared[] {
  const keyOf = (row: string[]) => row.slice(0, -1).join("\n");
  const old = new Map((table.base?.rows ?? []).map((r) => [keyOf(r), r]));
  const out = table.rows.map((row): Compared => {
    const was = old.get(keyOf(row));
    old.delete(keyOf(row));
    if (!table.base) return { row, state: "same", was: "" };
    if (!was) return { row, state: "added", was: "" };
    return was.at(-1) === row.at(-1) ? { row, state: "same", was: "" } : { row, state: "changed", was: was.at(-1)! };
  });
  return [...out, ...[...old.values()].map((row): Compared => ({ row, state: "removed", was: row.at(-1) ?? "" }))];
}

/** Block and network of a place such as `@Main ▶ NW3` or `Main\\NW3 (Title)`. */
export function networkOf(place: string): number {
  return Number(place.match(/(?:NW|SN|Network|Sieć)\s*(\d+)/i)?.[1] ?? 0);
}
