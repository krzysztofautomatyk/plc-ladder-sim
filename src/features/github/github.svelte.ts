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
import type { GithubChange, GithubConflict, GithubProject, GithubRepository, GithubSide, GithubStatus, GithubVersion } from "../../shared/types/github";
import { saveProjectQuietly } from "../projects/projectActions";
import { projectFiles } from "../projects/projectFiles.svelte";
import { explain, summary } from "./words";

const PAGE = 30;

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
  conflicts = $state.raw<GithubConflict[]>([]);
  /** The code that the user types on the page of GitHub. */
  code = $state("");
  private thenSend = false;
  private asked = 0;
  private cameBack = false;

  readonly account = $derived(this.status?.account ?? null);
  readonly link = $derived(this.status?.link ?? null);
  /** One line for the status bar and the tooltip; empty without a repository. */
  readonly summary = $derived.by(() => {
    const link = this.link;
    if (!link) return "";
    const parts = [
      link.changes.length ? t("zmiany: {0}", link.changes.length) : "",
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
      await this.commit(message.trim() || summary(this.link?.changes ?? []) || t("Zmiany"));
      return send ? this.push() : t("Wersja zapisana na tym komputerze.");
    });

  send = () => this.run(t("Wysyłanie…"), () => this.push());

  private async push(): Promise<string | void> {
    const res = await api.githubPush(this.project);
    if (res.ok) return t("Wysłano na GitHub.");
    if (res.error !== "remote_newer") must(res);
    // Somebody was faster: both sides are joined first, and then it goes out.
    return this.pullNow({}, true);
  }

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
    if (!this.link?.behind) {
      this.conflicts = [];
      return thenSend ? this.push() : t("Masz najnowszą wersję.");
    }
    // Nothing that was typed may get lost, so it becomes a version of its own first.
    if (this.link.changes.length) await this.commit(t("Zmiany przed pobraniem z GitHuba"));
    const pulled = must(await api.githubMerge(this.json ?? "", choices, t("Połączenie ze zmianami z GitHuba")));
    this.conflicts = pulled.kind === "conflicts" ? pulled.conflicts : [];
    this.thenSend = thenSend;
    if (pulled.kind === "up_to_date") return t("Masz najnowszą wersję.");
    if (pulled.kind === "conflicts") return;
    const project = this.project;
    await this.takeOver(pulled.project);
    must(await api.githubAccept(project, pulled.version));
    if (projectFiles.here) await projectFiles.write("never");
    if (thenSend) must(await api.githubPush(project));
    const renamed = pulled.renamed.length ? ` ${t("Zmieniono powtórzone nazwy: {0}.", pulled.renamed.join(", "))}` : "";
    return (thenSend ? t("Połączono zmiany i wysłano na GitHub.") : t("Pobrano zmiany z GitHuba.")) + renamed;
  }

  private async takeOver(project: GithubProject) {
    if (plc.status?.running) {
      const agreed = await dialogs.confirm({
        title: t("Zatrzymać symulację?"),
        text: t("Program zostanie zastąpiony wersją z GitHuba, więc symulacja musi się zatrzymać."),
        confirmLabel: t("Zatrzymaj i kontynuuj"),
      });
      if (!agreed) throw new Stop(t("Nic nie zmieniono."));
    }
    const here = plc.view === "github";
    if (!(await plc.importProjectJson(project.json, true))) throw new Stop(plc.message || t("Nic nie zmieniono."));
    // Opening a project closes every view; the result of this step is shown in the one it started from.
    if (here) {
      this.cameBack = true;
      plc.view = "github";
    }
    if (project.import_problem) plc.message = t("Otwarto bez importu z TIA Portal: {0}", project.import_problem);
  }

  changesOf = (version: string): Promise<CommandResult<GithubChange[]>> => api.githubChanges(this.project, version);

  /** An old version as the present program. It is a change like any other, so the history stays whole. */
  async restore(version: GithubVersion) {
    const agreed = await dialogs.confirm({
      title: t("Przywrócić wersję „{0}”?", version.title),
      text: this.link?.changes.length
        ? t("Projekt wróci do stanu z tej wersji. Zmiany, których nie ma w żadnej wersji, przepadną.")
        : t("Projekt wróci do stanu z tej wersji. Historia zostaje cała, a powrót zapiszesz jako nową wersję."),
      confirmLabel: t("Przywróć"),
      danger: !!this.link?.changes.length,
    });
    if (!agreed) return;
    await this.run(t("Przywracanie…"), async () => {
      await this.takeOver(must(await api.githubVersion(this.project, version.id)));
      return t("Przywrócono „{0}”. Zapisz to jako nową wersję, jeśli ma tak zostać.", version.title);
    });
  }

  // ── Repositories ──────────────────────────────────────────────────────────

  async loadRepositories() {
    const res = await api.githubRepositories();
    if (res.ok) this.repositories = res.data ?? [];
    else {
      this.repositories = [];
      this.error = explain(res.error);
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
    return this.push();
  }

  /** A project from GitHub into the application. */
  open = (repository: string) =>
    this.run(t("Otwieranie…"), async () => {
      const project = must(await api.githubArrive(repository));
      const known = plc.projects.find((p) => p.id === project.id);
      if (known && project.linked) throw new Stop(t("Projekt „{0}” jest już na tym komputerze i jest połączony. Otwórz go z listy projektów i pobierz zmiany.", known.name));
      if (known) {
        const agreed = await dialogs.confirm({
          title: t("Zastąpić projekt „{0}”?", known.name),
          text: t("Ten projekt jest już w aplikacji. Wersja z GitHuba go zastąpi."),
          confirmLabel: t("Zastąp"),
          danger: true,
        });
        if (!agreed) throw new Stop(t("Nic nie zmieniono."));
      }
      await this.takeOver(project);
      must(await api.githubArrived(project.id));
      return t("Otwarto projekt „{0}” z GitHuba.", project.name);
    });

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
