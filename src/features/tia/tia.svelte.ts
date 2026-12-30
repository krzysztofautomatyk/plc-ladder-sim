/** The transfer to TIA Portal and back, as the window knows it. */
import { localeTag, perLanguage, t } from "../../shared/i18n/index.svelte";
import { reasonOf } from "../mirror/mirror.svelte";
import type { PlcInterface } from "../../shared/types/mirror";
import { api } from "../../shared/ipc/api";
import { listenTiaStage } from "../../shared/ipc/events";
import type { TiaOrigin, TiaScope } from "../../shared/types";
import { progressOf, type TiaProgress } from "./tiaProgress";
import type {
  CommandResult,
  TiaAccess,
  TiaDifferences,
  TiaImport,
  TiaInspection,
  TiaPreview,
  TiaProject,
  TiaRequest,
  TiaResult,
  TiaSession,
  TiaSide,
  TiaStatus,
  TiaTarget,
} from "../../shared/types";

const REFRESH_MS = 3000;
const SYNC_MS = 400;

/** What a code of the backend means, and what to do. */
const REASONS = perLanguage((): Record<string, string> => ({
  AUTH_DENIED:
    t("Windows nie pozwala łączyć się z TIA Portal. Kliknij „Sprawdź dostęp”: aplikacja sprawdzi grupę „Siemens TIA Openness” i pomoże ją ustawić."),
  BRIDGE_NOT_INSTALLED: t("Nie znaleziono TIA Portal V17–V20 z zainstalowanym składnikiem Openness."),
  POLICY: t("Administrator tego komputera wyłączył połączenie z TIA Portal."),
  VERSION_UNKNOWN: t("Ta wersja TIA Portal nie jest jeszcze obsługiwana. Łącznik działa z V17–V20."),
  BRIDGE_BUILD_FAILED: t("Nie udało się przygotować łącznika z TIA Portal."),
  SDK_MISMATCH: t("Wersja Openness nie pasuje do TIA Portal."),
  PROJECT_CLOSED: t("W tym TIA Portal nie ma otwartego projektu."),
  TARGET_AMBIGUOUS: t("Nie ma już takiego CPU w projekcie."),
  CPU_ONLINE: t("TIA Portal jest online z tym CPU. Przejdź offline i spróbuj ponownie."),
  STALE_PLAN: t("Program zmienił się w międzyczasie. Porównaj jeszcze raz, żeby niczego nie zgubić."),
  CONFLICT: t("W TIA Portal jest już obiekt o tej nazwie."),
  NOT_READY: t("Najpierw usuń błędy z listy."),
  SDK_IMPORT_FAILED: t("TIA Portal nie przyjęło obiektu. Nic nie zostało zmienione."),
  BACKUP_FAILED:
    t("Nie udało się zapisać kopii starego bloku, więc nic nie zostało zmienione. Stary blok ma błędy i TIA Portal go nie wydaje: popraw go tam albo wyślij program bez kopii."),
  CANCELLED: t("Przerwano. Nic nie zostało zmienione."),
  RESULT_UNKNOWN: t("TIA Portal nie odpowiedziało. Sprawdź w nim, co zostało zmienione."),
  BUSY: t("Trwa już inny transfer."),
  NO_WINDOW: t("Nie udało się ustawić okna TIA Portal obok aplikacji."),
  NO_GROUP: t("W Windows nie ma grupy „Siemens TIA Openness”. Doinstaluj składnik Openness instalatorem TIA Portal."),
  ACCESS_REFUSED: t("Nie zatwierdzono pytania Windows, więc nic się nie zmieniło."),
  ACCESS_FAILED: t("Windows nie dodał konta do grupy. Potrzebne jest hasło administratora tego komputera."),
  NOT_REACHABLE: t("Nie ma połączenia ze sterownikiem. Sprawdź kabel, adres i wybraną kartę sieciową."),
  NO_INTERFACE: t("Tej karty sieciowej już nie ma. Kliknij „Znajdź karty sieciowe” jeszcze raz."),
  NEEDS_LOGIN:
    t("Sterownik wymaga hasła albo potwierdzenia certyfikatu. Połącz się z nim online w TIA Portal i przy otwartym połączeniu porównaj jeszcze raz."),
  UNSAVED: t("Masz niezapisane zmiany. Zapisz projekt i spróbuj ponownie."),
}));

/** These say it all; the words of TIA Portal would only confuse. */
const COMPLETE = perLanguage(() => ["AUTH_DENIED", "STALE_PLAN", "BUSY", "NO_GROUP", "ACCESS_REFUSED", "ACCESS_FAILED", "UNSAVED", "CANCELLED", "NO_INTERFACE", "POLICY"]);

const STAGES = perLanguage((): [RegExp, string][] => [
  [/^progress (\d+)\/(\d+) references (.*)/, t("Odsyłacze $1 z $2: $3")],
  [/^progress (\d+)\/(\d+) sums (.*)/, t("Sumy kontrolne $1 z $2: $3")],
  [/^tool references/, t("Czytanie odsyłaczy")],
  [/^tool sums/, t("Czytanie sum kontrolnych")],
  [/^tool safety/, t("Czytanie danych Safety")],
  [/^tool technology/, t("Czytanie obiektów technologicznych")],
  [/^technology (.*)/, t("Obiekt technologiczny: $1")],
  [/^tool alarms/, t("Eksport alarmów sterownika")],
  [/^tool aml/, t("Eksport urządzeń do pliku AML")],
  [/^tool texts/, t("Eksport tekstów projektu")],
  [/^texts (.*)/, t("Eksport tekstów: $1, duży projekt trwa kilka minut na język")],
  [/^tool archive/, t("Archiwizacja projektu")],
  [/^take/, t("Wczytywanie pliku do projektu w TIA Portal")],
  [/^online/, t("Łączenie ze sterownikiem")],
  [/^compare/, t("Porównywanie programu ze sterownikiem")],
  [/^progress (\d+)\/(\d+) device (.*)/, t("Urządzenie $1 z $2: $3")],
  [/^progress (\d+)\/(\d+) export (.*)/, t("Obiekt $1 z $2: $3")],
  [/^progress (\d+)\/(\d+) panel (.*)/, t("Panel HMI, obiekt $1 z $2: $3")],
  [/^list/, t("Spisywanie bloków, które się zmieniły")],
  [/^consent/, t("TIA Portal czeka na Twoją zgodę: w oknie „Openness access”, które jest teraz na wierzchu, kliknij „Yes to all”")],
  [/^attach/, t("Łączenie z TIA Portal")],
  [/^inspect/, t("Czytanie projektu TIA Portal")],
  [/^start/, t("Uruchamianie TIA Portal w tle, do minuty")],
  [/^create/, t("Tworzenie projektu i CPU")],
  [/^access/, t("Czekanie na wyłączny dostęp do projektu")],
  [/^tags/, t("Zapisywanie tagów")],
  [/^import (.*)/, t("Zapisywanie bloku $1")],
  [/^export (.*)/, t("Pobieranie: $1")],
  [/^compile (.*)/, t("Kompilacja: $1")],
  [/^compile/, t("Kompilacja w TIA Portal, duży projekt trwa kilka minut")],
  [/^save/, t("Zapisywanie projektu TIA Portal")],
  [/^subnets/, t("Czytanie podsieci")],
  [/^device (.*)/, t("Urządzenie: $1")],
  [/^read (.*)/, t("Przetwarzanie: $1")],
  [/^gsd/, t("Pobieranie plików GSD urządzeń")],
  [/^keep/, t("Zapisywanie importu")],
  [/^verify/, t("Odczyt kontrolny i porównanie")],
  [/^open/, t("Otwieranie projektu w TIA Portal, to może potrwać minutę")],
]);

const DONE = perLanguage((): Record<string, string> => ({ created: t("Utworzono"), replaced: t("Zastąpiono"), unchanged: t("Bez zmian") }));

export function tiaErrorText(error: string): string {
  const m = error.match(/^([A-Z_]+): ([\s\S]*)$/);
  const reason = m && REASONS()[m[1]!];
  if (!m || !reason) return error;
  const detail = m[2]!.replace(/\s+/g, " ").trim();
  return COMPLETE().includes(m[1]!) || !detail ? reason : `${reason} (${detail})`;
}

export function stageText(stage: string): string {
  const found = STAGES().find(([pattern]) => pattern.test(stage));
  return found ? stage.replace(found[0], found[1]) : stage;
}

/** What the user has come for. */
export type TiaMode = "home" | "whole" | "blocks" | "create" | "send" | "fetch" | "sync";

export interface TiaLogLine {
  at: number;
  kind: "title" | "step" | "ok" | "info" | "warning" | "error";
  text: string;
}

class TiaStore {
  mode = $state<TiaMode>("home");
  status = $state.raw<TiaStatus | null>(null);
  access = $state.raw<TiaAccess | null>(null);
  /** The window about the group of Windows is open. */
  askingAccess = $state(false);
  session = $state.raw<TiaSession | null>(null);
  project = $state.raw<TiaInspection | null>(null);
  cpu = $state("");
  preview = $state.raw<TiaPreview | null>(null);
  result = $state.raw<TiaResult | null>(null);
  imported = $state.raw<TiaImport | null>(null);
  differences = $state.raw<TiaDifferences | null>(null);
  /** The side to take of each row that is different. */
  choices = $state<Record<string, TiaSide>>({});
  requests = $state.raw<TiaRequest[]>([]);
  /** Everything that was done, oldest first. */
  log = $state.raw<TiaLogLine[]>([]);
  folder = $state("");
  /** Show TIA Portal next to the application when a transfer is done. */
  beside = $state(true);
  busy = $state("");
  progress = $state.raw<TiaProgress | null>(null);
  /** A whole project is being read, and that can be stopped. */
  reading = $state(false);
  stopping = $state(false);
  error = $state("");
  /** TIA Portal does not hand out the old block, so there can be no copy of it. */
  noCopy = $state(false);
  private sent = "";
  private timer: ReturnType<typeof setTimeout> | undefined;

  get target(): TiaTarget | null {
    if (!this.session || !this.cpu) return null;
    return { processId: this.session.processId, version: this.session.version, cpu: this.cpu };
  }

  get waiting(): TiaRequest[] {
    return this.requests.filter((r) => r.state === "pending");
  }

  /** The rows that wait for a choice. */
  get undecided() {
    return (this.differences?.rows ?? []).filter((r) => r.state === "changed" && !this.choices[r.key]);
  }

  watch(): () => void {
    const load = async () => {
      const res = await api.tiaRequests();
      if (res.ok && res.data && JSON.stringify(res.data) !== JSON.stringify(this.requests)) {
        this.requests = res.data;
      }
    };
    void load();
    const timer = setInterval(() => void load(), REFRESH_MS);
    const stage = listenTiaStage((text) => {
      if (!this.busy) return;
      const progress = progressOf(this.progress, text, Date.now());
      this.progress = progress;
      // Thousands of blocks would hide what matters in the log.
      if (progress && progress.at > 1 && progress.at < progress.of && progress.kind !== "device") this.busy = stageText(text);
      else this.step(stageText(text));
    });
    return () => {
      clearInterval(timer);
      void stage.then((stop) => stop());
    };
  }

  /** Tells the MCP server which project is open; none when it is not for Siemens. */
  share(project: TiaProject | null) {
    const content = JSON.stringify(project);
    clearTimeout(this.timer);
    if (content === this.sent) return;
    this.timer = setTimeout(() => {
      this.sent = content;
      void api.tiaSetProject(project);
    }, SYNC_MS);
  }

  note(kind: TiaLogLine["kind"], text: string) {
    this.log = [...this.log, { at: Date.now(), kind, text }];
  }

  private step(text: string) {
    this.busy = text;
    // One stage can be told twice.
    if (this.log.at(-1)?.text !== text) this.note("step", text);
  }

  logText(): string {
    const marks = { title: "==", step: "  ", ok: "OK", info: "  ", warning: "! ", error: "X " };
    return this.log
      .map((l) => `${new Date(l.at).toLocaleTimeString(localeTag())} ${marks[l.kind]} ${l.text}`)
      .join("\r\n");
  }

  /** Begins one of the things that the user can do here. */
  open(mode: TiaMode) {
    this.mode = mode;
    this.forget();
  }

  /** What was shown belongs to another project or CPU now. */
  forget() {
    this.preview = null;
    this.result = null;
    this.imported = null;
    this.differences = null;
    this.choices = {};
    this.error = "";
  }

  /** One thing at a time, with its error told. */
  async run<T>(text: string, action: () => Promise<CommandResult<T>>): Promise<T | null> {
    if (this.busy) return null;
    this.error = "";
    this.noCopy = false;
    this.step(text);
    try {
      const res = await action();
      if (res.ok) return (res.data ?? null) as T | null;
      this.error = tiaErrorText(res.error ?? t("Nieznany błąd"));
      this.noCopy = !!res.error?.startsWith("BACKUP_FAILED");
      this.note("error", this.error);
      return null;
    } finally {
      this.busy = "";
      this.progress = null;
    }
  }

  // -- access of Windows -------------------------------------------------------

  /** Quiet: only a missing access is worth a word when the view opens. */
  async lookAtAccess() {
    const res = await api.tiaAccess();
    if (res.ok && res.data) this.access = res.data;
  }

  async checkAccess() {
    this.askingAccess = true;
    this.access = null;
    this.access = await this.run(t("Sprawdzanie grupy „Siemens TIA Openness”"), () => api.tiaAccess());
  }

  async addAccess() {
    const access = await this.run(t("Dodawanie do grupy. Windows zapyta o zgodę administratora"), () =>
      api.tiaAddAccess(),
    );
    if (!access) return;
    this.access = access;
    this.note("ok", t("Konto {0} należy do grupy „Siemens TIA Openness”", access.user));
  }

  async leave(how: "restart" | "sign_out") {
    await this.run(how === "restart" ? t("Ponowne uruchamianie komputera") : t("Wylogowywanie"), () =>
      api.leaveWindows(how),
    );
  }

  // -- the project in TIA Portal -------------------------------------------------

  async refresh() {
    const status = await this.run(t("Szukanie TIA Portal"), () => api.tiaStatus());
    if (!status) return;
    this.status = status;
    if (status.problem) this.error = tiaErrorText(`${status.problem.code}: ${status.problem.message}`);
    const id = this.session?.processId;
    if (!status.sessions.some((s) => s.processId === id)) this.disconnect();
    if (!this.folder) this.folder = (await api.tiaDefaultFolder()).data ?? "";
  }

  disconnect() {
    this.session = null;
    this.project = null;
    this.cpu = "";
    this.forget();
  }

  async connect(session: TiaSession, cpu = "") {
    this.disconnect();
    const found = await this.run(t("Łączenie z TIA Portal"), () => api.tiaInspect(session.processId, session.version));
    if (!found) return;
    this.session = session;
    this.project = found;
    // With one CPU there is nothing to choose; with more the user has to.
    const names = found.cpus.map((c) => c.name);
    this.cpu = names.includes(cpu) ? cpu : names.length === 1 ? names[0]! : "";
    this.note("ok", t("Połączono z projektem {0}", found.project));
  }

  choose(cpu: string) {
    this.cpu = cpu;
    this.forget();
  }

  // -- to TIA Portal ---------------------------------------------------------------

  async plan(project: TiaProject) {
    const { target } = this;
    if (!target) return;
    this.forget();
    this.preview = await this.run(t("Porównywanie z TIA Portal"), () => api.tiaPreview(project, target));
  }

  async send(project: TiaProject, save: boolean, keepOld = true): Promise<boolean> {
    const { target, preview } = this;
    if (!target || !preview) return false;
    this.note("title", t("Wysyłanie „{0}” do {1} / {2}", project.name, preview.project, target.cpu));
    const result = await this.run(t("Przenoszenie do TIA Portal"), () =>
      api.tiaExport(project, target, preview.hash, save, keepOld),
    );
    // The plan is used up, whatever came of it.
    this.preview = null;
    this.finish(result);
    return result !== null;
  }

  async create(project: TiaProject, version: number, folder: string, name: string, cpu: string, order: string) {
    this.forget();
    this.note("title", t("Nowy projekt TIA Portal „{0}” z programem „{1}”", name, project.name));
    const result = await this.run(t("Przygotowanie bloków"), () =>
      api.tiaCreate(project, { version, folder, name, cpu, order }),
    );
    this.finish(result);
    return result !== null;
  }

  /** Keeps the result, and every part of it in the log. */
  finish(result: TiaResult | null) {
    this.result = result;
    if (!result) return;
    for (const o of result.objects) {
      this.note(o.action === "unchanged" ? "info" : "ok", `${DONE()[o.action] ?? o.action}: ${o.name}`);
    }
    for (const m of result.messages) this.note(m.level, `${m.path}: ${m.text}`);
    this.note(
      result.errors ? "error" : "ok",
      t("Kompilacja w TIA Portal: błędy {0}, ostrzeżenia {1}", result.errors, result.warnings),
    );
    const seen = result.verified;
    if (seen?.error) this.note("warning", t("Bez odczytu kontrolnego: {0}", seen.error));
    else if (seen?.different?.length) this.note("warning", t("Po odczycie inne są: {0}", seen.different.join("; ")));
    else if (seen) this.note("ok", t("Odczyt kontrolny: {0} sieci takich samych po obu stronach", seen.equal));
    if (result.backup) this.note("info", t("Kopie zastąpionych bloków: {0}", result.backup));
    if (result.path) this.note("ok", t("Projekt zapisany: {0}", result.path));
  }

  // -- from TIA Portal ---------------------------------------------------------------

  /** With `compile` the project in TIA Portal is compiled first. */
  async read(compile = false) {
    const { target } = this;
    if (!target) return;
    this.forget();
    this.note("title", t("Pobieranie programu {0} z TIA Portal", target.cpu));
    this.imported = await this.run(t("Pobieranie z TIA Portal"), () => api.tiaImport(target, compile));
    if (!this.imported) return;
    const { project, networks, kept, findings } = this.imported;
    for (const f of findings) this.note(f.level, `${f.at}: ${f.message}`);
    this.note(
      "ok",
      t("Pobrano: bloki {0}, tagi {1}, sieci {2}", project.programs.length, project.tags.length, networks + kept),
    );
  }

  /** Everything that a project of TIA Portal has. Gives its file here and the list of it. */
  async readWhole(origin: { processId: number; version: number; path: string }, scope: TiaScope) {
    this.forget();
    this.note("title", scope.before ? t("Odświeżanie importu z TIA Portal") : t("Import całego projektu z TIA Portal"));
    this.reading = true;
    this.stopping = false;
    const found = await this.run(t("Łączenie z TIA Portal"), () => api.tiaMirror(origin, scope));
    this.reading = false;
    if (!found) return null;
    const { mirror, changes } = found;
    if (changes) {
      const tell = (what: string, list: string[]) => {
        if (list.length) this.note("info", `${what} (${list.length}): ${list.slice(0, 200).join(", ")}`);
      };
      tell(t("Nowe"), changes.added);
      tell(t("Zmienione"), changes.changed);
      tell(t("Usunięte"), changes.removed);
    }
    for (const cpu of mirror.cpus) {
      for (const m of cpu.messages ?? []) this.note(m.level === "error" ? "error" : "warning", `${m.path}: ${m.text}`);
      const refused = cpu.items.filter((i) => i.error);
      for (const i of refused) this.note("warning", t("Bez zawartości: {0} – {1}", i.name, reasonOf(i)));
      this.note("ok", t("{0}: {1} obiektów, {2} bloków", cpu.name, cpu.items.length, cpu.items.filter((i) => i.kind === "block").length));
    }
    this.note("ok", t("Urządzenia: {0}, podsieci: {1}", mirror.devices?.length ?? 0, mirror.subnets?.length ?? 0));
    return found;
  }

  /** Sessions for the choice between the open project and its file, without a word. */
  async refreshQuietly() {
    if (this.busy) return;
    const res = await api.tiaStatus();
    if (res.ok && res.data) this.status = res.data;
  }

  private tell(notes: { what: string; text: string }[], files: string[]) {
    const names: Record<string, string> = { references: t("Odsyłacze"), sums: t("Sumy"), safety: "Safety", technology: t("Obiekty technologiczne"), alarms: t("Alarmy"), textlists: t("Listy tekstów"), aml: "AML", texts: t("Teksty"), archive: t("Archiwum") };
    // The first lines only name the method that was called.
    notes = notes.map((n) => ({ ...n, text: n.text.trim().split(/\r?\n/).at(-1)! }));
    if (notes.some((n) => /no exportable alarm/i.test(n.text))) this.note("info", t("Program nie ma alarmów do odczytania"));
    if (notes.some((n) => /no text list/i.test(n.text))) this.note("info", t("Program nie ma list tekstów alarmów"));
    notes = notes.filter((n) => !/no exportable alarm|no text list/i.test(n.text));
    for (const n of notes) this.note("warning", `${names[n.what] ?? n.what}: ${n.text}`);
    for (const f of files) this.note("ok", t("Zapisano: {0}", f));
    // Objects without cross-references are nothing that one can do something about.
    notes = notes.filter((n) => !n.text.includes("have no cross-references"));
    if (notes.length) this.error = t("Nie wszystko się udało: {0}{1}", notes.slice(0, 3).map((n) => `${names[n.what] ?? n.what} – ${n.text}`).join("; "), notes.length > 3 ? t(", i {0} innych w dzienniku", notes.length - 3) : "");
  }

  async tools(id: string, origin: TiaOrigin, what: string[], language = "") {
    this.note("title", t("Narzędzia TIA Portal"));
    this.reading = true;
    this.stopping = false;
    const done = await this.run(t("Łączenie z TIA Portal"), () => api.tiaTools(id, origin, what, language));
    this.reading = false;
    if (done) {
      this.tell(done.notes, done.files);
      this.note("ok", t("Gotowe"));
    }
    return done;
  }

  interfaces(origin: TiaOrigin) {
    return this.run(t("Szukanie kart sieciowych"), () => api.tiaInterfaces(origin));
  }

  async compareOnline(id: string, origin: TiaOrigin, way: PlcInterface) {
    this.note("title", t("Porównanie ze sterownikiem {0} przez {1}", way.cpu, way.pc));
    const done = await this.run(t("Łączenie ze sterownikiem"), () => api.tiaCompareOnline(id, origin, way));
    if (done) this.note("ok", t("Porównano ze sterownikiem"));
    return done;
  }

  async take(origin: TiaOrigin, what: "aml" | "texts") {
    this.note("title", what === "aml" ? t("Urządzenia z pliku AML do TIA Portal") : t("Teksty z Excela do TIA Portal"));
    const done = await this.run(t("Wybór pliku"), () => api.tiaTake(origin, what));
    if (!done) return;
    for (const m of done.messages) this.note(m.level === "error" ? "error" : "info", m.text || t("Wczytano"));
    if (done.messages.some((m) => m.level === "error")) this.error = t("TIA Portal nie przyjęło pliku. Powód jest w dzienniku poniżej.");
    else this.note("ok", t("Wczytano do otwartego projektu. Sprawdź zmiany w TIA Portal i zapisz je tam."));
  }

  /** The worker stops after the block that it is at. */
  async stopReading() {
    this.stopping = true;
    await api.tiaMirrorCancel();
  }

  // -- both ways -----------------------------------------------------------------------

  async compare(project: TiaProject, compile = false) {
    const { target } = this;
    if (!target) return;
    this.forget();
    this.note("title", t("Porównanie „{0}” z {1} / {2}", project.name, this.project?.project, target.cpu));
    this.differences = await this.run(t("Czytanie programu z TIA Portal"), () =>
      api.tiaCompare(project, target, compile),
    );
    if (!this.differences) return;
    const other = this.differences.rows.filter((r) => r.state !== "same");
    this.note("ok", other.length ? t("Różnice: {0}", other.map((r) => r.name).join(", ")) : t("Obie strony są takie same"));
  }

  chooseAll(side: TiaSide) {
    const changed = (this.differences?.rows ?? []).filter((r) => r.state === "changed");
    this.choices = Object.fromEntries(changed.map((r) => [r.key, side]));
  }

  /**
   * Makes both sides equal. TIA Portal comes first: when it refuses, nothing here has
   * changed. Gives the program for this side, or null when it went wrong.
   */
  async synchronize(project: TiaProject, save: boolean): Promise<TiaProject | null> {
    const { target, differences } = this;
    if (!target || !differences || this.undecided.length || differences.uncompiled) return null;
    const choices = { ...this.choices };
    this.note("title", t("Synchronizacja „{0}” z {1} / {2}", project.name, this.project?.project, target.cpu));
    for (const row of differences.rows) {
      const side = row.state === "changed" ? choices[row.key] : row.state === "only_tia" ? "tia" : "here";
      if (row.state !== "same") this.note("info", `${row.name}: ${side === "tia" ? t("z TIA Portal do aplikacji") : t("z aplikacji do TIA Portal")}`);
    }
    const both = await this.run(t("Łączenie obu wersji"), () =>
      api.tiaMerge(project, target, differences.tia, choices),
    );
    if (!both) return null;
    const preview = await this.run(t("Plan zmian w TIA Portal"), () => api.tiaPreview(both, target));
    if (!preview) return null;
    if (preview.tia !== differences.tia) {
      this.error = REASONS().STALE_PLAN!;
      this.note("error", this.error);
      return null;
    }
    if (!preview.ready) {
      this.error = REASONS().NOT_READY!;
      this.differences = { ...differences, findings: preview.findings };
      for (const f of preview.findings) this.note(f.level, `${f.at}: ${f.message}`);
      return null;
    }
    const result = await this.run(t("Przenoszenie do TIA Portal"), () => api.tiaExport(both, target, preview.hash, save, true));
    if (!result) return null;
    this.differences = null;
    this.choices = {};
    this.finish(result);
    return both;
  }

  // -- afterwards --------------------------------------------------------------------------

  /** The application on the left, TIA Portal on the right. */
  async sideBySide(created: boolean) {
    const session = created ? null : this.target;
    // A TIA Portal that runs without a window has nothing to show.
    if (!created && (!session || !this.session?.withWindow)) return;
    const text = created ? t("Otwieranie projektu w TIA Portal, to może potrwać minutę") : t("Ustawianie okien obok siebie");
    const before = this.log.length;
    await this.run(text, () => api.tiaSideBySide(session));
    if (!this.log.slice(before).some((l) => l.kind === "error")) {
      this.note("ok", t("TIA Portal jest otwarte obok aplikacji"));
    }
    if (created) await this.refresh();
  }

  async showFolder() {
    await this.run(t("Otwieranie folderu"), () => api.tiaOpenCreated(true));
  }

  async decide(id: string, done: boolean, note: string) {
    const list = await this.run(t("Zapisywanie odpowiedzi"), () => api.tiaDecide(id, done, note));
    if (list) this.requests = list;
  }
}

export const tia = new TiaStore();
