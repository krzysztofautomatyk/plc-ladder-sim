/** The transfer to TIA Portal and back, as the window knows it. */
import { reasonOf } from "../../features/mirror/mirror.svelte";
import type { PlcInterface } from "../../features/mirror/types";
import { api, listenTiaStage, type TiaOrigin, type TiaScope } from "../lib/api";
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
} from "../lib/types";

const REFRESH_MS = 3000;
const SYNC_MS = 400;

/** What a code of the backend means, and what to do. */
const REASONS: Record<string, string> = {
  AUTH_DENIED:
    "Windows nie pozwala łączyć się z TIA Portal. Kliknij „Sprawdź dostęp”: aplikacja sprawdzi grupę „Siemens TIA Openness” i pomoże ją ustawić.",
  BRIDGE_NOT_INSTALLED: "Nie znaleziono TIA Portal V17–V20 z zainstalowanym składnikiem Openness.",
  BRIDGE_BUILD_FAILED: "Nie udało się przygotować łącznika z TIA Portal.",
  SDK_MISMATCH: "Wersja Openness nie pasuje do TIA Portal.",
  PROJECT_CLOSED: "W tym TIA Portal nie ma otwartego projektu.",
  TARGET_AMBIGUOUS: "Nie ma już takiego CPU w projekcie.",
  CPU_ONLINE: "TIA Portal jest online z tym CPU. Przejdź offline i spróbuj ponownie.",
  STALE_PLAN: "Program zmienił się w międzyczasie. Porównaj jeszcze raz, żeby niczego nie zgubić.",
  CONFLICT: "W TIA Portal jest już obiekt o tej nazwie.",
  NOT_READY: "Najpierw usuń błędy z listy.",
  SDK_IMPORT_FAILED: "TIA Portal nie przyjęło obiektu. Nic nie zostało zmienione.",
  BACKUP_FAILED:
    "Nie udało się zapisać kopii starego bloku, więc nic nie zostało zmienione. Stary blok ma błędy i TIA Portal go nie wydaje: popraw go tam albo wyślij program bez kopii.",
  CANCELLED: "Przerwano. Nic nie zostało zmienione.",
  RESULT_UNKNOWN: "TIA Portal nie odpowiedziało. Sprawdź w nim, co zostało zmienione.",
  BUSY: "Trwa już inny transfer.",
  NO_WINDOW: "Nie udało się ustawić okna TIA Portal obok aplikacji.",
  NO_GROUP: "W Windows nie ma grupy „Siemens TIA Openness”. Doinstaluj składnik Openness instalatorem TIA Portal.",
  ACCESS_REFUSED: "Nie zatwierdzono pytania Windows, więc nic się nie zmieniło.",
  ACCESS_FAILED: "Windows nie dodał konta do grupy. Potrzebne jest hasło administratora tego komputera.",
  NOT_REACHABLE: "Nie ma połączenia ze sterownikiem. Sprawdź kabel, adres i wybraną kartę sieciową.",
  NO_INTERFACE: "Tej karty sieciowej już nie ma. Kliknij „Znajdź karty sieciowe” jeszcze raz.",
  NEEDS_LOGIN:
    "Sterownik wymaga hasła albo potwierdzenia certyfikatu. Połącz się z nim online w TIA Portal i przy otwartym połączeniu porównaj jeszcze raz.",
  UNSAVED: "Masz niezapisane zmiany. Zapisz projekt i spróbuj ponownie.",
};

/** These say it all; the words of TIA Portal would only confuse. */
const COMPLETE = ["AUTH_DENIED", "STALE_PLAN", "BUSY", "NO_GROUP", "ACCESS_REFUSED", "ACCESS_FAILED", "UNSAVED", "CANCELLED", "NO_INTERFACE"];

const STAGES: [RegExp, string][] = [
  [/^progress (\d+)\/(\d+) references (.*)/, "Odsyłacze $1 z $2: $3"],
  [/^progress (\d+)\/(\d+) sums (.*)/, "Sumy kontrolne $1 z $2: $3"],
  [/^tool references/, "Czytanie odsyłaczy"],
  [/^tool sums/, "Czytanie sum kontrolnych"],
  [/^tool safety/, "Czytanie danych Safety"],
  [/^tool technology/, "Czytanie obiektów technologicznych"],
  [/^technology (.*)/, "Obiekt technologiczny: $1"],
  [/^tool alarms/, "Eksport alarmów sterownika"],
  [/^tool aml/, "Eksport urządzeń do pliku AML"],
  [/^tool texts/, "Eksport tekstów projektu"],
  [/^texts (.*)/, "Eksport tekstów: $1, duży projekt trwa kilka minut na język"],
  [/^tool archive/, "Archiwizacja projektu"],
  [/^take/, "Wczytywanie pliku do projektu w TIA Portal"],
  [/^online/, "Łączenie ze sterownikiem"],
  [/^compare/, "Porównywanie programu ze sterownikiem"],
  [/^progress (\d+)\/(\d+) device (.*)/, "Urządzenie $1 z $2: $3"],
  [/^progress (\d+)\/(\d+) export (.*)/, "Obiekt $1 z $2: $3"],
  [/^progress (\d+)\/(\d+) panel (.*)/, "Panel HMI, obiekt $1 z $2: $3"],
  [/^list/, "Spisywanie bloków, które się zmieniły"],
  [/^consent/, "TIA Portal czeka na Twoją zgodę: w oknie „Openness access”, które jest teraz na wierzchu, kliknij „Yes to all”"],
  [/^attach/, "Łączenie z TIA Portal"],
  [/^inspect/, "Czytanie projektu TIA Portal"],
  [/^start/, "Uruchamianie TIA Portal w tle, do minuty"],
  [/^create/, "Tworzenie projektu i CPU"],
  [/^access/, "Czekanie na wyłączny dostęp do projektu"],
  [/^tags/, "Zapisywanie tagów"],
  [/^import (.*)/, "Zapisywanie bloku $1"],
  [/^export (.*)/, "Pobieranie: $1"],
  [/^compile (.*)/, "Kompilacja: $1"],
  [/^compile/, "Kompilacja w TIA Portal, duży projekt trwa kilka minut"],
  [/^save/, "Zapisywanie projektu TIA Portal"],
  [/^subnets/, "Czytanie podsieci"],
  [/^device (.*)/, "Urządzenie: $1"],
  [/^read (.*)/, "Przetwarzanie: $1"],
  [/^gsd/, "Pobieranie plików GSD urządzeń"],
  [/^keep/, "Zapisywanie importu"],
  [/^verify/, "Odczyt kontrolny i porównanie"],
  [/^open/, "Otwieranie projektu w TIA Portal, to może potrwać minutę"],
];

const DONE: Record<string, string> = { created: "Utworzono", replaced: "Zastąpiono", unchanged: "Bez zmian" };

export function tiaErrorText(error: string): string {
  const m = error.match(/^([A-Z_]+): ([\s\S]*)$/);
  const reason = m && REASONS[m[1]!];
  if (!m || !reason) return error;
  const detail = m[2]!.replace(/\s+/g, " ").trim();
  return COMPLETE.includes(m[1]!) || !detail ? reason : `${reason} (${detail})`;
}

export function stageText(stage: string): string {
  const found = STAGES.find(([pattern]) => pattern.test(stage));
  return found ? stage.replace(found[0], found[1]) : stage;
}

/** What the user has come for. */
export type TiaMode = "home" | "whole" | "create" | "send" | "fetch" | "sync";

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
      .map((l) => `${new Date(l.at).toLocaleTimeString()} ${marks[l.kind]} ${l.text}`)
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

  private async run<T>(text: string, action: () => Promise<CommandResult<T>>): Promise<T | null> {
    if (this.busy) return null;
    this.error = "";
    this.noCopy = false;
    this.step(text);
    try {
      const res = await action();
      if (res.ok) return (res.data ?? null) as T | null;
      this.error = tiaErrorText(res.error ?? "Nieznany błąd");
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
    this.access = await this.run("Sprawdzanie grupy „Siemens TIA Openness”", () => api.tiaAccess());
  }

  async addAccess() {
    const access = await this.run("Dodawanie do grupy. Windows zapyta o zgodę administratora", () =>
      api.tiaAddAccess(),
    );
    if (!access) return;
    this.access = access;
    this.note("ok", `Konto ${access.user} należy do grupy „Siemens TIA Openness”`);
  }

  async leave(how: "restart" | "sign_out") {
    await this.run(how === "restart" ? "Ponowne uruchamianie komputera" : "Wylogowywanie", () =>
      api.leaveWindows(how),
    );
  }

  // -- the project in TIA Portal -------------------------------------------------

  async refresh() {
    const status = await this.run("Szukanie TIA Portal", () => api.tiaStatus());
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
    const found = await this.run("Łączenie z TIA Portal", () => api.tiaInspect(session.processId, session.version));
    if (!found) return;
    this.session = session;
    this.project = found;
    // With one CPU there is nothing to choose; with more the user has to.
    const names = found.cpus.map((c) => c.name);
    this.cpu = names.includes(cpu) ? cpu : names.length === 1 ? names[0]! : "";
    this.note("ok", `Połączono z projektem ${found.project}`);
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
    this.preview = await this.run("Porównywanie z TIA Portal", () => api.tiaPreview(project, target));
  }

  async send(project: TiaProject, save: boolean, keepOld = true): Promise<boolean> {
    const { target, preview } = this;
    if (!target || !preview) return false;
    this.note("title", `Wysyłanie „${project.name}” do ${preview.project} / ${target.cpu}`);
    const result = await this.run("Przenoszenie do TIA Portal", () =>
      api.tiaExport(project, target, preview.hash, save, keepOld),
    );
    // The plan is used up, whatever came of it.
    this.preview = null;
    this.finish(result);
    return result !== null;
  }

  async create(project: TiaProject, version: number, folder: string, name: string, cpu: string, order: string) {
    this.forget();
    this.note("title", `Nowy projekt TIA Portal „${name}” z programem „${project.name}”`);
    const result = await this.run("Przygotowanie bloków", () =>
      api.tiaCreate(project, { version, folder, name, cpu, order }),
    );
    this.finish(result);
    return result !== null;
  }

  /** Keeps the result, and every part of it in the log. */
  private finish(result: TiaResult | null) {
    this.result = result;
    if (!result) return;
    for (const o of result.objects) {
      this.note(o.action === "unchanged" ? "info" : "ok", `${DONE[o.action] ?? o.action}: ${o.name}`);
    }
    for (const m of result.messages) this.note(m.level, `${m.path}: ${m.text}`);
    this.note(
      result.errors ? "error" : "ok",
      `Kompilacja w TIA Portal: błędy ${result.errors}, ostrzeżenia ${result.warnings}`,
    );
    const seen = result.verified;
    if (seen?.error) this.note("warning", `Bez odczytu kontrolnego: ${seen.error}`);
    else if (seen?.different?.length) this.note("warning", `Po odczycie inne są: ${seen.different.join("; ")}`);
    else if (seen) this.note("ok", `Odczyt kontrolny: ${seen.equal} sieci takich samych po obu stronach`);
    if (result.backup) this.note("info", `Kopie zastąpionych bloków: ${result.backup}`);
    if (result.path) this.note("ok", `Projekt zapisany: ${result.path}`);
  }

  // -- from TIA Portal ---------------------------------------------------------------

  /** With `compile` the project in TIA Portal is compiled first. */
  async read(compile = false) {
    const { target } = this;
    if (!target) return;
    this.forget();
    this.note("title", `Pobieranie programu ${target.cpu} z TIA Portal`);
    this.imported = await this.run("Pobieranie z TIA Portal", () => api.tiaImport(target, compile));
    if (!this.imported) return;
    const { project, networks, kept, findings } = this.imported;
    for (const f of findings) this.note(f.level, `${f.at}: ${f.message}`);
    this.note(
      "ok",
      `Pobrano: bloki ${project.programs.length}, tagi ${project.tags.length}, sieci ${networks + kept}`,
    );
  }

  /** Everything that a project of TIA Portal has. Gives its file here and the list of it. */
  async readWhole(origin: { processId: number; version: number; path: string }, scope: TiaScope) {
    this.forget();
    this.note("title", scope.before ? "Odświeżanie importu z TIA Portal" : "Import całego projektu z TIA Portal");
    this.reading = true;
    this.stopping = false;
    const found = await this.run("Łączenie z TIA Portal", () => api.tiaMirror(origin, scope));
    this.reading = false;
    if (!found) return null;
    const { mirror, changes } = found;
    if (changes) {
      const tell = (what: string, list: string[]) => {
        if (list.length) this.note("info", `${what} (${list.length}): ${list.slice(0, 200).join(", ")}`);
      };
      tell("Nowe", changes.added);
      tell("Zmienione", changes.changed);
      tell("Usunięte", changes.removed);
    }
    for (const cpu of mirror.cpus) {
      for (const m of cpu.messages ?? []) this.note(m.level === "error" ? "error" : "warning", `${m.path}: ${m.text}`);
      const refused = cpu.items.filter((i) => i.error);
      for (const i of refused) this.note("warning", `Bez zawartości: ${i.name} – ${reasonOf(i)}`);
      this.note("ok", `${cpu.name}: ${cpu.items.length} obiektów, ${cpu.items.filter((i) => i.kind === "block").length} bloków`);
    }
    this.note("ok", `Urządzenia: ${mirror.devices?.length ?? 0}, podsieci: ${mirror.subnets?.length ?? 0}`);
    return found;
  }

  /** Sessions for the choice between the open project and its file, without a word. */
  async refreshQuietly() {
    if (this.busy) return;
    const res = await api.tiaStatus();
    if (res.ok && res.data) this.status = res.data;
  }

  private tell(notes: { what: string; text: string }[], files: string[]) {
    const names: Record<string, string> = { references: "Odsyłacze", sums: "Sumy", safety: "Safety", technology: "Obiekty technologiczne", alarms: "Alarmy", textlists: "Listy tekstów", aml: "AML", texts: "Teksty", archive: "Archiwum" };
    // The first lines only name the method that was called.
    notes = notes.map((n) => ({ ...n, text: n.text.trim().split(/\r?\n/).at(-1)! }));
    if (notes.some((n) => /no exportable alarm/i.test(n.text))) this.note("info", "Program nie ma alarmów do odczytania");
    if (notes.some((n) => /no text list/i.test(n.text))) this.note("info", "Program nie ma list tekstów alarmów");
    notes = notes.filter((n) => !/no exportable alarm|no text list/i.test(n.text));
    for (const n of notes) this.note("warning", `${names[n.what] ?? n.what}: ${n.text}`);
    for (const f of files) this.note("ok", `Zapisano: ${f}`);
    // Objects without cross-references are nothing that one can do something about.
    notes = notes.filter((n) => !n.text.includes("have no cross-references"));
    if (notes.length) this.error = `Nie wszystko się udało: ${notes.slice(0, 3).map((n) => `${names[n.what] ?? n.what} – ${n.text}`).join("; ")}${notes.length > 3 ? `, i ${notes.length - 3} innych w dzienniku` : ""}`;
  }

  async tools(id: string, origin: TiaOrigin, what: string[], language = "") {
    this.note("title", "Narzędzia TIA Portal");
    this.reading = true;
    this.stopping = false;
    const done = await this.run("Łączenie z TIA Portal", () => api.tiaTools(id, origin, what, language));
    this.reading = false;
    if (done) {
      this.tell(done.notes, done.files);
      this.note("ok", "Gotowe");
    }
    return done;
  }

  interfaces(origin: TiaOrigin) {
    return this.run("Szukanie kart sieciowych", () => api.tiaInterfaces(origin));
  }

  async compareOnline(id: string, origin: TiaOrigin, way: PlcInterface) {
    this.note("title", `Porównanie ze sterownikiem ${way.cpu} przez ${way.pc}`);
    const done = await this.run("Łączenie ze sterownikiem", () => api.tiaCompareOnline(id, origin, way));
    if (done) this.note("ok", "Porównano ze sterownikiem");
    return done;
  }

  async take(origin: TiaOrigin, what: "aml" | "texts") {
    this.note("title", what === "aml" ? "Urządzenia z pliku AML do TIA Portal" : "Teksty z Excela do TIA Portal");
    const done = await this.run("Wybór pliku", () => api.tiaTake(origin, what));
    if (!done) return;
    for (const m of done.messages) this.note(m.level === "error" ? "error" : "info", m.text || "Wczytano");
    if (done.messages.some((m) => m.level === "error")) this.error = "TIA Portal nie przyjęło pliku. Powód jest w dzienniku poniżej.";
    else this.note("ok", "Wczytano do otwartego projektu. Sprawdź zmiany w TIA Portal i zapisz je tam.");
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
    this.note("title", `Porównanie „${project.name}” z ${this.project?.project} / ${target.cpu}`);
    this.differences = await this.run("Czytanie programu z TIA Portal", () =>
      api.tiaCompare(project, target, compile),
    );
    if (!this.differences) return;
    const other = this.differences.rows.filter((r) => r.state !== "same");
    this.note("ok", other.length ? `Różnice: ${other.map((r) => r.name).join(", ")}` : "Obie strony są takie same");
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
    this.note("title", `Synchronizacja „${project.name}” z ${this.project?.project} / ${target.cpu}`);
    for (const row of differences.rows) {
      const side = row.state === "changed" ? choices[row.key] : row.state === "only_tia" ? "tia" : "here";
      if (row.state !== "same") this.note("info", `${row.name}: ${side === "tia" ? "z TIA Portal do aplikacji" : "z aplikacji do TIA Portal"}`);
    }
    const both = await this.run("Łączenie obu wersji", () =>
      api.tiaMerge(project, target, differences.tia, choices),
    );
    if (!both) return null;
    const preview = await this.run("Plan zmian w TIA Portal", () => api.tiaPreview(both, target));
    if (!preview) return null;
    if (preview.tia !== differences.tia) {
      this.error = REASONS.STALE_PLAN!;
      this.note("error", this.error);
      return null;
    }
    if (!preview.ready) {
      this.error = REASONS.NOT_READY!;
      this.differences = { ...differences, findings: preview.findings };
      for (const f of preview.findings) this.note(f.level, `${f.at}: ${f.message}`);
      return null;
    }
    const result = await this.run("Przenoszenie do TIA Portal", () => api.tiaExport(both, target, preview.hash, save, true));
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
    const text = created ? "Otwieranie projektu w TIA Portal, to może potrwać minutę" : "Ustawianie okien obok siebie";
    const before = this.log.length;
    await this.run(text, () => api.tiaSideBySide(session));
    if (!this.log.slice(before).some((l) => l.kind === "error")) {
      this.note("ok", "TIA Portal jest otwarte obok aplikacji");
    }
    if (created) await this.refresh();
  }

  async showFolder() {
    await this.run("Otwieranie folderu", () => api.tiaOpenCreated(true));
  }

  async decide(id: string, done: boolean, note: string) {
    const list = await this.run("Zapisywanie odpowiedzi", () => api.tiaDecide(id, done, note));
    if (list) this.requests = list;
  }
}

export const tia = new TiaStore();
