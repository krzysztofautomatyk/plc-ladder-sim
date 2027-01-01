/** Words for what the simulated CPU reports. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { S7Change, S7Event, S7Reason, S7State } from "../../shared/types/s7";

export const STATES = perLanguage((): Record<S7State, string> => ({ empty: t("nie wczytano"), stop: "STOP", run: "RUN", pause: t("PAUZA"), fault: t("BŁĄD") }));

const ERRORS = perLanguage((): Record<string, string> => ({
  S7_NOT_LOADED: t("Najpierw wczytaj program do symulatora."),
  S7_FAULT: t("CPU zatrzymało się na błędzie programu. Zrób restart, a potem uruchom je ponownie."),
  S7_NO_STATE: t("Nie ma zapamiętanego stanu."),
  S7_NO_NUMBER: t("Tej zmiennej nie da się narysować, bo nie jest liczbą ani bitem"),
  S7_NO_VARIABLE: t("Symulator nie zna takiej zmiennej"),
  S7_BAD_VALUE: t("Ta wartość nie pasuje do typu zmiennej"),
  S7_NO_PLACE: t("W instalacji nie ma takiego miejsca."),
  S7_NOT_RUNNING: t("Sterownik nie pracuje. Uruchom go, a potem ustaw zmienne."),
  S7_NO_SET: t("Symulator nie zna tego zestawu zmiennych. Spróbuj jeszcze raz."),
  S7_SET_CHANGED: t("Zestaw zmienił się w międzyczasie. Sprawdź go i spróbuj jeszcze raz."),
  S7_SET_PROPOSED: t("Zestaw czeka na zatwierdzenie."),
  S7_CHANGED: t("Program zmienił się w międzyczasie. Zastosuj zmiany jeszcze raz."),
  S7_OTHER_CPU: t("W symulatorze pracuje inny sterownik"),
  S7_NO_CPU: t("W imporcie nie ma tego sterownika."),
  OFFER_WAITS: t("Klient MCP (AI) zmienił ten projekt. Najpierw zdecyduj na pasku u góry, czy bierzesz jego wersję."),
  NO_MIRROR: t("Na tym komputerze nie ma danych importu. Zaimportuj projekt jeszcze raz."),
}));

export function errorText(error: string | null | undefined): string {
  const [code = "", ...rest] = (error ?? "").split(": ");
  const known = ERRORS()[code];
  if (!known) return error || t("Nieznany błąd");
  return known.endsWith(".") ? known : `${known}: ${rest.join(": ")}`;
}

export function eventText(e: Pick<S7Event, "kind" | "text">): string {
  const more = e.text ? ` (${e.text})` : "";
  switch (e.kind) {
    case "index":
      return t("Indeks tablicy poza zakresem{0}", more);
    case "pointer":
      return t("Wskaźnik prowadzi poza pamięć{0}", more);
    case "block":
      return t("Nie ma bloku danych{0}", more);
    case "depth":
      return t("Za głębokie wywołania bloków{0}", more);
    case "time":
      return t("Cykl nie kończy się: pętla bez końca");
    default:
      return `${e.kind}${more}`;
  }
}

/** Kinds of notes in the order of their weight. */
export const NOTES = perLanguage((): [kind: string, title: string, about: string][] => [
  ["code", t("Bloki bez kodu"), t("TIA Portal ich nie wydało. Symulator wywołuje z nich tylko to, co znają odsyłacze, i to bez parametrów.")],
  ["instruction", t("Nieobsługiwane instrukcje"), t("To miejsce programu się nie wykonuje, reszta bloku działa.")],
  ["structure", t("Skoki i kroki"), t("Symulator nie znalazł celu skoku albo kroku sekwencji.")],
  ["text", t("Nieczytelny kod"), t("Tej sieci nie dało się odczytać, więc się nie wykonuje.")],
  ["name", t("Nieznane parametry"), t("Wywołanie ma parametr, którego blok nie zna.")],
  ["type", t("Nieznane typy"), t("Zmienne tego typu nie mają zawartości.")],
  ["event", t("Bloki OB zdarzeń"), t("Sprzęt w symulatorze nie zgłasza zdarzeń, więc te bloki OB nigdy się nie wykonują.")],
  ["stub", t("Instrukcje udawane"), t("Dotyczą sprzętu albo komunikacji. Kończą się od razu, bez błędu i bez danych.")],
  ["narrow", t("Przypisania bez konwersji"), t("Wartość traci część zakresu albo ułamek. TIA Portal nie skompiluje takiego wiersza bez jawnej konwersji, na przykład REAL_TO_INT.")],
  ["passivation", t("Moduły F-I/O bez pasywacji"), t("Program czyta bloki danych tych modułów. Symulator ich nie pasywuje: PASS_OUT, QBAD i ACK_REQ zostają FALSE, dopóki ich nie wymusisz.")],
  ["constant", t("Stałe sprzętowe"), t("Numery sprzętu nadaje TIA Portal. W symulatorze mają wartość 0.")],
]);

/** Why the running CPU has not taken a program. */
export function reasonText({ kind, text, stops }: S7Reason): string {
  if (stops) return t("Próba na kopii zatrzymała sterownik: {0}", eventText({ kind, text }));
  if (kind === "force") return t("Zmienna {0} jest wymuszona, a w nowym programie jej nie ma albo ma inny typ. Najpierw zwolnij wymuszenie.", text);
  const title = NOTES().find(([k]) => k === kind)?.[1];
  return title ? `${title}: ${text}` : text;
}

const some = (names: string[]) => names.slice(0, 4).join(", ") + (names.length > 4 ? "…" : "");

/** What did not come over as it was; nothing when all did. */
export function changeText({ fresh, changed, steps, events, plant }: S7Change): string[] {
  return [
    fresh.length && t("Od wartości początkowej zaczynają: {0}.", some(fresh)),
    changed.length && t("Prawdziwy CPU mógłby wyzerować całe bloki: {0}.", some(changed)),
    steps.length && t("Aktywny krok zniknął z sekwencji: {0}.", some(steps)),
    events.length && t("Próba zgłosiła błędy, które nie zatrzymują sterownika: {0}.", some(events.map(eventText))),
    plant.length && t("Instalacja nie znajduje już zmiennych: {0}.", some(plant)),
  ].filter((line): line is string => !!line);
}
