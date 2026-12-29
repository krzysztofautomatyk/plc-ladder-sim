/** Words for the tables that the tools of TIA Portal make, and what has changed in them. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";
import type { MirrorTable } from "../../../shared/types/mirror";

export const TABLES = perLanguage((): Record<string, { title: string; about: string; head: string[] }> => ({
  references: {
    title: t("Odsyłacze z TIA"),
    about: t("Każde miejsce, w którym TIA Portal widzi użycie tagu, zmiennej DB, typu albo bloku."),
    head: [t("Obiekt"), t("Adres"), t("Użyty w"), t("Miejsce"), t("Dostęp"), t("Rodzaj")],
  },
  unused: { title: t("Nieużywane według TIA"), about: t("Obiekty, dla których TIA Portal nie zna żadnego użycia."), head: [t("Obiekt"), t("Typ"), t("Adres"), t("Ścieżka")] },
  sums: {
    title: t("Sumy kontrolne"),
    about: t("Odcisk każdego bloku. Ustaw odbiór, a następny odczyt pokaże, co się od niego zmieniło."),
    head: [t("Obiekt"), t("Typ"), t("Część"), t("Wartość")],
  },
  safety: {
    title: t("Safety"),
    about: t("Ustawienia, grupy czasowe i sygnatury bloków F. Jednostkę czasu cyklu sprawdź w TIA Portal: Openness jej nie podaje. Bez hasła widać tylko część danych."),
    head: [t("Obiekt"), t("Co"), t("Wartość")],
  },
  technology: { title: t("Obiekty technologiczne"), about: t("Osie, regulatory PID i inne obiekty z parametrami."), head: [t("Obiekt"), t("Typ"), t("Parametr"), t("Wartość")] },
  alarms: { title: t("Alarmy sterownika"), about: t("Teksty alarmów programu we wszystkich językach projektu."), head: [] },
  textlists: { title: t("Listy tekstów alarmów"), about: t("Teksty, które alarmy wstawiają zamiast wartości."), head: [] },
  online: { title: t("Różnice ze sterownikiem"), about: t("Obiekty, które w sterowniku są inne niż w projekcie."), head: [t("Obiekt"), t("Stan"), t("Ścieżka"), t("Szczegóły")] },
}));

/** Words of Openness in the cells, which are the same in every language of TIA Portal. */
const WORDS = perLanguage((): Record<string, string> => ({
  ObjectsDifferent: t("różny"),
  LeftMissing: t("tylko w sterowniku"),
  RightMissing: t("tylko w projekcie"),
  CompareIrrelevant: t("bez porównania"),
  Read: t("odczyt"),
  Write: t("zapis"),
  RW: t("odczyt i zapis"),
  Call: t("wywołanie"),
  Undefined: t("powiązanie"),
  Declaration: t("deklaracja"),
  Multiinstance: t("multiinstancja"),
  InstanceDB: t("DB instancji"),
  Open: t("otwarcie DB"),
  Password: t("Hasło programu Safety"),
  set: t("ustawione"),
  "not set": t("brak"),
  "System version": t("Wersja systemu Safety"),
  "Change history": t("Historia zmian F"),
  "Safety mode can be disabled": t("Tryb Safety można wyłączyć"),
  "Runtime group": t("Grupa czasowa F"),
  "Maximum cycle time": t("Maksymalny czas cyklu (wartość z TIA)"),
  "Warn cycle time": t("Próg ostrzeżenia czasu cyklu (wartość z TIA)"),
  Settings: t("Ustawienia"),
  on: t("włączona"),
  off: t("wyłączona"),
  yes: t("tak"),
  no: t("nie"),
  Code: t("Kod"),
  ProgramCode: t("Kod programu"),
  Comments: t("Komentarze"),
  Interface: t("Interfejs"),
  TextualInterface: t("Teksty interfejsu"),
  Texts: t("Teksty"),
  Properties: t("Właściwości"),
  LibraryType: t("Typ z biblioteki"),
  Alarms: t("Alarmy"),
  Supervisions: t("Nadzory"),
  TechnologyObject: t("Obiekt technologiczny"),
  Events: t("Zdarzenia"),
  Software: t("Program"),
}));
/** Only in the columns that hold such words, and never in a name of the project. */
const WORDY: Record<string, number[]> = { references: [4], sums: [2], safety: [1, 2], online: [1] };

export function cell(key: string, column: number, text: string): string {
  if (!WORDY[key]?.includes(column)) return text;
  const signed = text.match(/^(\S+) BlockOfflineSignature$/);
  return signed ? t("Sygnatura {0}", signed[1]) : (WORDS()[text] ?? text);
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
