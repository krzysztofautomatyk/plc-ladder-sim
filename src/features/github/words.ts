/** What the backend says in one word, as a sentence for the user. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { GithubArea, GithubChange, GithubKind } from "../../shared/types/github";

const PROBLEMS = perLanguage((): Record<string, string> => ({
  signed_out: t("GitHub nie przyjął logowania. Zaloguj się ponownie."),
  bad_token: t("GitHub nie zna tego tokenu. Skopiuj go jeszcze raz w całości."),
  no_tool: t("GitHub CLI nie jest zalogowany. Uruchom w terminalu: gh auth login"),
  offline: t("Brak połączenia z GitHubem. Sprawdź internet i spróbuj ponownie."),
  forbidden: t("Token nie ma prawa do tej operacji. Utwórz token z uprawnieniem „repo”."),
  limit: t("GitHub przyjął za dużo zapytań. Spróbuj za kilka minut."),
  not_found: t("Nie ma takiego repozytorium albo nie masz do niego dostępu."),
  name_taken: t("Masz już repozytorium o tej nazwie. Wybierz inną."),
  bad_name: t("Nazwa może mieć tylko litery bez polskich znaków, cyfry, kropkę, myślnik i podkreślenie."),
  no_message: t("Napisz krótko, co się zmieniło."),
  expired: t("Kod wygasł. Zacznij logowanie od nowa."),
  denied: t("Logowanie zostało przerwane."),
  busy: t("Poprzednia operacja jeszcze trwa. Spróbuj za chwilę."),
  not_linked: t("Ten projekt nie jest połączony z GitHubem."),
  already_linked: t("Ten projekt jest już połączony z GitHubem."),
  empty: t("To repozytorium jest puste, więc nie ma czego otworzyć."),
  not_empty: t("To repozytorium nie jest puste. Projekt można wysłać tylko do pustego."),
  no_project: t("W tej wersji nie ma pliku projektu (.plcproj)."),
  damaged: t("Plik projektu na GitHubie jest uszkodzony i nie da się go odczytać. Otwórz wcześniejszą wersję na innym komputerze albo popraw plik na stronie GitHuba."),
  remote_newer: t("Na GitHubie są nowsze wersje. Najpierw je pobierz."),
  nothing_changed: t("Od ostatniej wersji nic się nie zmieniło."),
  changes_first: t("Projekt ma zmiany, których nie ma w żadnej wersji. Najpierw zapisz wersję."),
  stale: t("Historia zmieniła się w międzyczasie. Spróbuj jeszcze raz."),
  too_large: t("Projekt jest za duży dla GitHuba (limit to 95 MB)."),
}));

export const explain = (error: string | null | undefined): string => PROBLEMS()[error ?? ""] ?? t("GitHub: {0}", error);

const AREAS = perLanguage((): Record<GithubArea, string> => ({
  program: t("Program"),
  block: t("Blok"),
  tag: t("Tag"),
  watch: t("Tabela Watch"),
  modbus: t("Mapa Modbus"),
  memory: t("Pamięć i wartości początkowe"),
  import: t("Import z TIA Portal"),
  project: t("Ustawienia projektu"),
}));

const KINDS = perLanguage((): Record<GithubKind, string> => ({
  added: t("dodano"),
  removed: t("usunięto"),
  changed: t("zmieniono"),
}));

export const kindName = (kind: GithubKind) => KINDS()[kind];

/** What the project keeps beside its programs, by the name of the field. */
const PARTS = perLanguage((): Record<string, string> => ({
  "s7:plant": t("Obiekt symulacji S7"),
  "s7:hmi": t("Wizualizacja"),
  "s7:watch": t("Lista zmiennych S7"),
  "s7:trials": t("Scenariusze testów S7"),
  "s7:record": t("Ustawienia nagrywania przebiegów S7"),
  "tia:formats": t("Format wyświetlania wartości"),
  "tia:mirror": t("Wszystkie bloki S7 z importu"),
}));

/** `Program Motor`; a part without a name of its own is only `Mapa Modbus`. */
export function subject({ area, name }: Pick<GithubChange, "area" | "name">): string {
  if (area === "project" && name === "name") return t("Nazwa projektu");
  if (area === "project" && name === "order") return t("Kolejność programów albo tagów");
  if (area === "project" || area === "import") {
    const part = PARTS()[name];
    if (part) return part;
  }
  return ["program", "block", "tag", "watch"].includes(area) ? `${AREAS()[area]} ${name}` : AREAS()[area];
}

/** A name for a repository from the one of the project. */
export function repositoryName(project: string): string {
  const plain = project.replace(/ł/g, "l").replace(/Ł/g, "L").normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  return plain.replace(/[^A-Za-z0-9._-]+/g, "-").replace(/^[-.]+|[-.]+$/g, "").slice(0, 100) || "plc-project";
}

/** A first line for a version, when the user has not written one. */
export function summary(changes: GithubChange[]): string {
  const named = changes.slice(0, 3).map(subject);
  const more = changes.length - named.length;
  return [...named, ...(more > 0 ? [t("i {0} więcej", more)] : [])].join(", ");
}
