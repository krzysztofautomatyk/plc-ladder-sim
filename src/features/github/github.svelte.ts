/**
 * The open project and its repository on GitHub.
 *
 * What comes from GitHub is put into the editor first and only then becomes the last version here (`accept`), so a
 * question that the user refuses, or an error, never leaves the history ahead of the program.
 */
import { untrack } from "svelte";
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import type { CommandResult } from "../../shared/types";
import type { GithubArrival, GithubChange, GithubConflict, GithubHolds, GithubProject, GithubRepository, GithubSide, GithubSpot, GithubStatus, GithubVersion } from "../../shared/types/github";
import { saveProjectQuietly } from "../projects/projectActions";
import { projectFiles } from "../projects/projectFiles.svelte";
import { savedFile } from "../../shared/stores/savedFile.svelte";
import { explain, summary } from "./words";

const PAGE = 30;
/** So many repositories are asked about at once, and so many at all: the ones that were changed last. */
const ASKED = 25;
const ASKED_AT_ALL = 200;

/** A repository that did not open by itself: the user chooses a place in it, or reads where was looked. */
export type Unopened = { repository: string } & Exclude<GithubArrival, { kind: "ready" }>;

/** Ends an action; its text is already the sentence for the user. */
class Stop extends Error {}

function must<T>(res: CommandResult<T>): T {
  if (!res.ok) throw new Stop(explain(res.error));
  return res.data as T;
}

class Github {
  status = $state.raw<GithubStatus | null>(null);
  /** What is going on, for the button and the line at the top. */
  busy = $state("");
  error = $state("");
  note = $state("");
  versions = $state.raw<GithubVersion[]>([]);
  hasMore = $state(false);
  repositories = $state.raw<GithubRepository[] | null>(null);
  /** What the repositories have, as far as GitHub has told. */
  contents = $state.raw<Record<string, GithubHolds>>({});
  /** Whether it is still being asked. */
  looking = $state(false);
  unopened = $state.raw<Unopened | null>(null);
  conflicts = $state.raw<GithubConflict[]>([]);
  /** The code that the user types on the page of GitHub. */
  code = $state("");
  private thenSend = false;
  /** The version on GitHub that the open questions are about. */
  private seen: string | null = null;
  private asked = 0;
  private cameBack = false;
  /** Whether the last `takeOver` has come to its end. */
  private replaced = false;

  readonly account = $derived(this.status?.account ?? null);
  readonly link = $derived(this.status?.link ?? null);
  /** The older version that is open now, with edits or without; null when it is the newest one. */
  readonly visited = $derived(this.link?.visited ?? null);
  /** The first line of a version for which the user writes nothing. */
  readonly suggested = $derived(this.visited ? (this.link?.edited ? t("Na podstawie wersji „{0}”", this.visited.title) : t("Powrót do wersji „{0}”", this.visited.title)) : summary(this.link?.changes ?? []));
  /** One line for the status bar and the tooltip; empty without a repository. */
  readonly summary = $derived.by(() => {
    const link = this.link;
    if (!link) return "";
    const parts = [
      this.visited ? t("starsza wersja") : link.changes.length ? t("zmiany: {0}", link.changes.length) : "",
      link.ahead ? t("do wysłania: {0}", link.ahead) : "",
      link.behind ? t("do pobrania: {0}", link.behind) : "",
    ].filter(Boolean);
    return parts.join(", ") || t("aktualny");
  });

  private get json(): string | null {
    return plc.activeProjectId === null ? null : JSON.stringify(plc.buildProjectFile());
  }

  /** Called once by the window: looks again whenever another project is open or one was saved. */
  follow() {
    $effect(() => {
      void [plc.activeProjectId, plc.savedProjectAt];
      untrack(() => {
        if (!this.busy) void this.refresh();
      });
    });
  }

  async refresh() {
    const turn = ++this.asked;
    const project = plc.activeProjectId;
    const res = await api.githubStatus(this.json);
    if (turn !== this.asked) return;
    if (!res.ok) {
      this.status = this.status && { ...this.status, link: null };
      this.error = explain(res.error);
      return;
    }
    this.status = res.data ?? null;
    if (project && this.link) await this.loadVersions(project, Math.max(PAGE, this.versions.length));
    else this.versions = [];
  }

  private async loadVersions(project: string, count: number) {
    const res = await api.githubHistory(project, 0, count);
    if (!res.ok || project !== plc.activeProjectId) return;
    this.versions = res.data ?? [];
    this.hasMore = this.versions.length === count;
  }

  more = () => this.loadVersions(this.project, this.versions.length + PAGE);

  private get project(): string {
    return plc.activeProjectId ?? "";
  }

  /** One action at a time. Afterwards the status is read again, also after an error. */
  private async run(what: string, action: () => Promise<string | void>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = what;
    this.error = this.note = "";
    try {
      this.note = (await action()) ?? "";
      return true;
    } catch (e) {
      this.error = e instanceof Stop ? e.message : explain(e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      await this.refresh();
      this.busy = "";
    }
  }

  // ── Account ───────────────────────────────────────────────────────────────

  signIn = (token: string) => this.run(t("Logowanie…"), async () => this.welcome(must(await api.githubSignIn(token)).login));
  signInTool = () => this.run(t("Logowanie…"), async () => this.welcome(must(await api.githubSignInTool()).login));

  private welcome(login: string): string {
    this.repositories = null;
    return t("Zalogowano jako {0}", login);
  }

  signInBrowser = () =>
    this.run(t("Czekam na potwierdzenie w przeglądarce…"), async () => {
      try {
        this.code = must(await api.githubDevice()).code;
        must(await api.githubPage({ kind: "device" }));
        return this.welcome(must(await api.githubDeviceDone()).login);
      } finally {
        this.code = "";
      }
    });

  stopSignIn = () => api.githubDeviceStop();

  signOut = () =>
    this.run(t("Wylogowanie…"), async () => {
      must(await api.githubSignOut());
      this.repositories = null;
      return t("Wylogowano. Token został usunięty z tego komputera.");
    });

  // ── Versions ──────────────────────────────────────────────────────────────

  private async save() {
    if (!(await saveProjectQuietly())) throw new Stop(plc.message || t("Projekt nie został zapisany."));
  }

  private async commit(message: string) {
    await this.save();
    must(await api.githubCommit(this.json ?? "", message));
  }

  /** A version of the project as it is now, and the way to GitHub. */
  saveVersion = (message: string, send: boolean) =>
    this.run(send ? t("Wysyłanie…") : t("Zapisywanie wersji…"), async () => {
      await this.commit(message.trim() || this.suggested || t("Zmiany"));
      return send ? this.push() : t("Wersja zapisana na tym komputerze.");
    });

  send = () => this.run(t("Wysyłanie…"), () => this.push());

  private async push(): Promise<string | void> {
    const res = await api.githubPush(this.project);
    if (res.ok) return this.sent();
    if (res.error !== "remote_newer") must(res);
    // Somebody was faster: both sides are joined first, and then it goes out.
    return this.pullNow({}, true);
  }

  /** With the place: on another computer it is the one to open. */
  private sent = () => (this.link ? t("Wysłano na GitHub: {0}, gałąź {1}.", this.link.full_name, this.link.branch) : t("Wysłano na GitHub."));

  look = () => this.run(t("Sprawdzanie GitHuba…"), async () => void must(await api.githubFetch(this.project)));

  /** The look of a view that has just opened: being offline is no error then. */
  async lookQuietly() {
    // The view came back in the middle of an action, and what that action says has to stay.
    if (this.cameBack) return void (this.cameBack = false);
    await this.run(t("Sprawdzanie GitHuba…"), async () => {
      const res = await api.githubFetch(this.project);
      if (res.error !== "offline" && res.error !== "signed_out") must(res);
    });
  }

  pull = () => this.run(t("Pobieranie…"), () => this.pullNow({}, false));

  /** The answers of the user to what both sides have changed. */
  resolve = (choices: Record<string, GithubSide>) => this.run(t("Pobieranie…"), () => this.pullNow(choices, this.thenSend));

  dropConflicts() {
    this.conflicts = [];
  }

  private async pullNow(choices: Record<string, GithubSide>, thenSend: boolean): Promise<string | void> {
    must(await api.githubFetch(this.project));
    await this.refresh();
    if (!this.link) throw new Stop(this.error || t("Nic nie zmieniono."));
    if (!this.link.behind) {
      this.conflicts = [];
      return thenSend ? this.push() : t("Masz najnowszą wersję.");
    }
    // An old version that is only looked at is no work of its own: it would undo everything after it.
    if (this.visited && this.link.last) {
      if (this.link.edited) throw new Stop(t("Otwarta jest starsza wersja z Twoimi zmianami. Wróć do najnowszej wersji albo zapisz tę jako nową, a potem pobierz zmiany."));
      await this.show(this.link.last);
    }
    // Nothing that was typed may get lost, so it becomes a version of its own first.
    if (this.link.changes.length) await this.commit(t("Zmiany przed pobraniem z GitHuba"));
    const seen = this.seen;
    const pulled = must(await api.githubMerge(this.json ?? "", choices, seen, t("Połączenie ze zmianami z GitHuba")));
    this.conflicts = pulled.kind === "conflicts" ? pulled.conflicts : [];
    this.seen = pulled.kind === "conflicts" ? pulled.there : null;
    this.thenSend = thenSend;
    if (pulled.kind === "up_to_date") return t("Masz najnowszą wersję.");
    // The answers were about a version that is not the last one any more, so they do not count.
    if (pulled.kind === "conflicts") return Object.keys(choices).length && seen !== pulled.there ? t("W międzyczasie na GitHub przyszła nowsza wersja. Wybierz jeszcze raz.") : undefined;
    const project = this.project;
    await this.takeOver(pulled.project);
    must(await api.githubAccept(project, pulled.version));
    if (projectFiles.here) await projectFiles.write("never");
    if (thenSend) must(await api.githubPush(project));
    const renamed = pulled.renamed.length ? ` ${t("Zmieniono powtórzone nazwy: {0}.", pulled.renamed.join(", "))}` : "";
    return (thenSend ? t("Połączono zmiany i wysłano na GitHub.") : t("Pobrano zmiany z GitHuba.")) + renamed;
  }

  private async mayReplace() {
    if (plc.status?.running) {
      const agreed = await dialogs.confirm({
        title: t("Zatrzymać symulację?"),
        text: t("Program zostanie zastąpiony wersją z GitHuba, więc symulacja musi się zatrzymać."),
        confirmLabel: t("Zatrzymaj i kontynuuj"),
      });
      if (!agreed) throw new Stop(t("Nic nie zmieniono."));
    }
  }

  private async takeOver(project: GithubProject, asked = false) {
    if (!asked) await this.mayReplace();
    const here = plc.view === "github";
    if (!(await plc.importProjectJson(project.json, true))) throw new Stop(plc.message || t("Nic nie zmieniono."));
    this.replaced = true;
    // Opening a project closes every view; the result of this step is shown in the one it started from.
    if (here) {
      this.cameBack = true;
      plc.view = "github";
    }
    if (project.import_problem) plc.problem = t("Otwarto bez importu z TIA Portal: {0}", project.import_problem);
  }

  changesOf = (version: string): Promise<CommandResult<GithubChange[]>> => api.githubChanges(this.project, version);

  /** A version into the window. From here on it is known that it is not the newest one. */
  private async show(version: GithubVersion) {
    const project = this.project;
    const before = { visited: this.visited, edited: !!this.link?.edited, json: this.json ?? "" };
    const loaded = must(await api.githubVersion(project, version.id));
    await this.mayReplace();
    // Noted before the program changes: were the application closed in between, the old version would pass for new work.
    must(await api.githubVisit(loaded.json, version.id));
    try {
      await this.takeOver(loaded, true);
    } catch (e) {
      await this.stay(project, before);
      throw e;
    }
    must(await api.githubVisit(this.json ?? "", version.id));
    await this.refresh();
  }

  /** The program was not replaced after all, so the note about the open version goes back as well. */
  private async stay(project: string, { visited, edited, json }: { visited: GithubVersion | null; edited: boolean; json: string }) {
    // Measured against the version itself, edits stay known as edits.
    const from = visited && edited ? (await api.githubVersion(project, visited.id)).data?.json : json;
    await api.githubVisit(from ?? json, visited?.id ?? null);
  }

  /**
   * An old version, or the newest one again, as the open project. The history stays as it is. What is in no version yet
   * becomes one first, on this computer only. Edits of an old version would undo everything after it there, so they
   * become a project of their own.
   */
  async goTo(version: GithubVersion) {
    if (this.busy || !this.link) return;
    const { edited, changes } = this.link;
    if (changes.length && (!this.visited || edited)) {
      if (!edited && !this.account) {
        this.note = "";
        this.error = this.signInFirst();
        return;
      }
      const agreed = await dialogs.confirm({
        title: t("Przejść do wersji „{0}”?", version.title),
        text: edited
          ? t("Otwarta starsza wersja ma Twoje zmiany. Zachowam je jako osobny projekt na liście, bo zapisane tutaj cofnęłyby nowsze wersje.")
          : t("Projekt ma zmiany, których nie ma jeszcze w żadnej wersji. Najpierw zapiszę je jako wersję na tym komputerze, więc nic nie zginie."),
        confirmLabel: t("Zapisz zmiany i przejdź"),
      });
      if (!agreed) return;
    }
    await this.run(t("Otwieranie wersji…"), async () => {
      await this.save();
      // Drafts of the views have just become a part of the project, so it is looked at again.
      await this.refresh();
      const link = this.link as GithubStatus["link"];
      // Without an answer nobody knows whether something would get lost.
      if (!link) throw new Stop(this.error || t("Nic nie zmieniono."));
      const opened = t("Otwarto wersję „{0}”.", version.title);
      if (link.visited && link.edited) {
        const name = await this.beside(this.project, t("{0} (na podstawie „{1}”)", plc.projectName, link.visited.title), () => this.show(version));
        return `${opened} ${t("Twoje zmiany są w osobnym projekcie „{0}”.", name)}`;
      }
      let kept = "";
      if (link.changes.length && !link.visited) {
        if (!this.account) throw new Stop(this.signInFirst());
        kept = t("Zmiany przed przejściem do „{0}”", version.title);
        await this.commit(kept);
      }
      await this.show(version);
      return kept ? `${opened} ${t("Twoje zmiany są w historii jako „{0}”.", kept)}` : opened;
    });
  }

  /** Keeps a copy of a project in the list while `step` replaces it. A step that is refused leaves none behind. */
  private async beside(id: string, wanted: string, step: () => Promise<void>): Promise<string> {
    const copy = await plc.keepCopy(id, wanted);
    if (!copy) throw new Stop(plc.message || t("Nic nie zmieniono."));
    const name = plc.projects.find((p) => p.id === copy)?.name ?? wanted;
    this.replaced = false;
    try {
      await step();
    } catch (e) {
      if (!this.replaced) await plc.deleteProject(copy);
      throw e;
    }
    return name;
  }

  private signInFirst = () => t("Projekt ma zmiany, których nie ma w żadnej wersji. Zaloguj się, żeby je najpierw zapisać.");

  /** The way back from an old version. */
  async goToNewest() {
    if (this.link?.last) await this.goTo(this.link.last);
  }

  /** A version as a project file, for a person without GitHub or for the archive. */
  saveVersionFile = (version: GithubVersion) =>
    this.run(t("Zapisywanie pliku…"), async () => {
      const path = must(await api.githubSaveVersion(this.project, version.id));
      if (!path) return;
      savedFile.show({ name: path.split(/[\\/]/).at(-1) ?? path, path, unchanged: false }, t("Wersja zapisana w pliku"));
      return t("Zapisano {0}", path);
    });

  // ── Repositories ──────────────────────────────────────────────────────────

  async loadRepositories() {
    const res = await api.githubRepositories();
    if (res.ok) this.repositories = res.data ?? [];
    else {
      this.repositories = [];
      this.error = explain(res.error);
      return;
    }
    this.looking = true;
    try {
      await this.lookInside(this.repositories.map((r) => r.full_name).slice(0, ASKED_AT_ALL));
    } finally {
      this.looking = false;
    }
  }

  /** The list is there at once; what the repositories have comes little by little. Without it the list works as well. */
  private async lookInside(names: string[]) {
    for (let at = 0; at < names.length; at += ASKED) {
      const list = this.repositories;
      const res = await api.githubContents(names.slice(at, at + ASKED));
      if (!res.ok || list !== this.repositories) return;
      this.contents = { ...this.contents, ...res.data };
    }
  }

  async publish(name: string, description: string, isPrivate: boolean) {
    if (!isPrivate) {
      const agreed = await dialogs.confirm({
        title: t("Udostępnić projekt publicznie?"),
        text: t("Każdy w internecie zobaczy cały projekt: programy, tagi, komentarze i import z TIA Portal."),
        confirmLabel: t("Udostępnij publicznie"),
        danger: true,
      });
      if (!agreed) return;
    }
    await this.run(t("Tworzenie repozytorium…"), async () => {
      await this.save();
      must(await api.githubCreate(this.json ?? "", name, description, isPrivate));
      return this.first();
    });
  }

  /** The open project into an empty repository, for example one of a company. */
  connect = (repository: string) =>
    this.run(t("Łączenie…"), async () => {
      await this.save();
      must(await api.githubConnect(this.json ?? "", repository));
      return this.first();
    });

  private async first(): Promise<string | void> {
    this.repositories = null;
    must(await api.githubCommit(this.json ?? "", t("Pierwsza wersja projektu")));
    // From now on there is a link, and the answer names it.
    await this.refresh();
    return this.push();
  }

  /** A project from GitHub into the application. `spot` is the answer of the user when there are several. */
  open = (repository: string, spot: GithubSpot | null = null) =>
    this.run(t("Otwieranie…"), async () => {
      this.unopened = null;
      const arrival = must(await api.githubArrive(repository, spot));
      if (arrival.kind !== "ready") {
        this.unopened = { repository, ...arrival };
        return;
      }
      const { project } = arrival;
      const known = plc.projects.find((p) => p.id === project.id);
      if (known && project.linked) return this.openKnown(known.id!, known.name, repository, arrival.spot);
      if (known) await this.replaceKnown(known.id!, known.name, project);
      else await this.takeOver(project);
      must(await api.githubArrived(project.id));
      return t("Otwarto projekt „{0}” z GitHuba.", project.name);
    });

  /** The project is here with its history: it is opened, and what is new comes to it. */
  private async openKnown(id: string, name: string, repository: string, { branch, file }: GithubSpot): Promise<string | void> {
    if (!(await plc.openProject(id))) throw new Stop(plc.message || t("Nic nie zmieniono."));
    if (plc.view !== "github") {
      this.cameBack = true;
      plc.view = "github";
    }
    await this.refresh();
    const link = this.link;
    if (link?.full_name.toLowerCase() !== repository.toLowerCase() || link.branch !== branch || link.file !== file) {
      throw new Stop(t("Projekt „{0}” jest już połączony z innym miejscem: {1}. Odłącz go, jeśli ma brać wersje z {2}.", name, link ? [link.full_name, link.branch, link.file].join(", ") : "?", [repository, branch, file].join(", ")));
    }
    return this.pullNow({}, false);
  }

  /** The project of the same name that is here without a history stays as a copy, because it can differ. */
  private async replaceKnown(id: string, name: string, project: GithubProject) {
    const agreed = await dialogs.confirm({
      title: t("Projekt „{0}” jest już w aplikacji", name),
      text: t("Otworzę wersję z GitHuba, a obecny stan zostanie na liście projektów jako kopia."),
      confirmLabel: t("Otwórz i zachowaj kopię"),
    });
    if (!agreed) throw new Stop(t("Nic nie zmieniono."));
    if (id === plc.activeProjectId) await this.save();
    await this.beside(id, t("{0} (przed GitHubem)", name), () => this.takeOver(project));
  }

  async unlink() {
    const unsent = this.link?.ahead ?? 0;
    const agreed = await dialogs.confirm({
      title: t("Odłączyć projekt od GitHuba?"),
      text: unsent
        ? t("Niewysłane wersje: {0}. Przepadną razem z historią na tym komputerze. Repozytorium na GitHubie zostanie.", unsent)
        : t("Historia zniknie z tego komputera, a projekt i repozytorium na GitHubie zostaną."),
      confirmLabel: t("Odłącz"),
      danger: true,
    });
    if (!agreed) return;
    await this.run(t("Odłączanie…"), async () => {
      must(await api.githubUnlink(this.project));
      this.conflicts = [];
      return t("Projekt nie jest już połączony z GitHubem.");
    });
  }

  async page(version?: string) {
    const res = await api.githubPage(version ? { kind: "version", project: this.project, version } : { kind: "project", project: this.project });
    if (!res.ok) this.error = explain(res.error);
  }
}

export const github = new Github();
