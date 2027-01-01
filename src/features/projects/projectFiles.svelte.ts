/** Project files on the disk: opening, saving and the list of the last ones. */
import { isTauri } from "@tauri-apps/api/core";
import { localeTag, t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import type { RecentFile } from "../../shared/types";
import { parseProjectFile } from "../../shared/project/watchTables";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { savedFile } from "../../shared/stores/savedFile.svelte";

const fileName = (path: string) => path.split(/[\\/]/).at(-1) ?? path;
/** How the backend says that a file is not as it was left. */
const CHANGED = "FILE_CHANGED: ";

class ProjectFiles {
  private all = $state.raw<RecentFile[]>([]);
  readonly projects = $derived(this.all.filter((r) => r.kind === "project"));
  readonly tia = $derived(this.all.filter((r) => r.kind === "tia"));

  /** In the browser there are no files, only its own storage. */
  readonly here = isTauri();

  async load() {
    if (!this.here) return;
    const res = await api.recentFiles();
    if (res.ok && res.data) this.all = res.data;
  }

  async forget(path: string) {
    const res = await api.forgetRecentFile(path);
    if (res.ok && res.data) this.all = res.data;
  }

  /** The file of the open project, if it has one. */
  pathOf(id: string | null): string {
    return this.projects.find((r) => r.id === id)?.path ?? "";
  }

  /** With a path one of the list, else what the user chooses. */
  async open(path: string | null = null): Promise<boolean> {
    const res = await api.openProjectFile(path, false);
    if (!res.ok) {
      plc.problem = t("Nie udało się otworzyć pliku: {0}", res.error);
      await this.load();
      return false;
    }
    if (!res.data) return false;
    const { path: from, json, import_problem: problem } = res.data;
    const doc = parseProjectFile(json).project;
    const known = plc.projects.find((p) => p.id === doc?.id);
    if (doc && known && known.savedAt > doc.savedAt) {
      const agreed = await dialogs.confirm({
        title: t("Otworzyć „{0}” z pliku?", doc.name),
        text: t("W aplikacji jest nowsza wersja tego projektu ({0}) niż w pliku ({1}). Plik ją zastąpi.", new Date(known.savedAt).toLocaleString(localeTag()), new Date(doc.savedAt).toLocaleString(localeTag())),
        confirmLabel: t("Otwórz z pliku"),
      });
      if (!agreed) return false;
    }
    const opened = await plc.importProjectJson(json, true);
    if (opened) {
      const name = fileName(from);
      if (problem) plc.problem = t("Otwarto {0}, ale bez importu z TIA Portal: {1}. Import zostaje w pliku.", name, problem);
      else plc.message = t("Otwarto {0}", name);
    }
    await this.load();
    return opened;
  }

  /** A project from a file as one of its own, beside the one it may be a copy of. */
  async importCopy(): Promise<boolean> {
    const res = await api.openProjectFile(null, true);
    if (!res.ok) plc.problem = t("Nie udało się otworzyć pliku: {0}", res.error);
    if (!res.ok || !res.data) return false;
    const { json, import_problem: problem } = res.data;
    const done = await plc.importProjectJson(json);
    if (done && problem) plc.problem = t("Zaimportowano {0}, ale bez importu z TIA Portal: {1}.", plc.projectName, problem);
    return done;
  }

  /** The open project as a file for somebody else. The project keeps the file that it has. */
  async exportCopy(): Promise<string | null> {
    const doc = plc.buildProjectFile();
    const res = await api.writeProjectFile(JSON.stringify(doc), "copy");
    if (!res.ok) savedFile.fail(`${doc.name}.plcproj`, res.error ?? "");
    if (!res.ok || !res.data) return null;
    savedFile.show({ name: fileName(res.data), path: res.data, unchanged: false }, t("Kopia projektu zapisana"));
    plc.message = t("Zapisano {0}", res.data);
    return res.data;
  }

  /** Files that somebody else has changed, as far as the user was told while nobody was asked. */
  private told = new Set<string>();

  /** The file is not the one that was written here last: the user decides which version stays. */
  private async changed(path: string, quiet: boolean): Promise<string | null> {
    if (quiet) {
      if (!this.told.has(path)) plc.problem = t("Plik {0} zmienił się poza aplikacją, więc autozapis go nie nadpisuje. Projekt jest zapisany w aplikacji. Użyj Zapisz, żeby zdecydować, co ma zostać.", path);
      this.told.add(path);
      return null;
    }
    const agreed = await dialogs.confirm({
      title: t("Nadpisać plik zmieniony poza aplikacją?"),
      text: t("Plik {0} zmienił się od ostatniego zapisu, na przykład na innym komputerze. Nadpisanie usunie te zmiany. Projekt jest już zapisany w aplikacji, więc możesz też zapisać go jako nowy plik.", path),
      confirmLabel: t("Nadpisz plik"),
      danger: true,
    });
    if (agreed) return this.write("over");
    plc.message = t("Plik został bez zmian. Projekt jest zapisany tylko w aplikacji.");
    return null;
  }

  /** Writes the open project into its file. A project without one asks for a place. */
  async write(ask: "always" | "if_new" | "never" | "over"): Promise<string | null> {
    if (!this.here) return null;
    const doc = plc.buildProjectFile();
    const res = await api.writeProjectFile(JSON.stringify(doc), ask);
    if (!res.ok) {
      if (res.error?.startsWith(CHANGED)) return this.changed(res.error.slice(CHANGED.length), ask === "never");
      savedFile.fail(`${doc.name}.plcproj`, res.error ?? "");
      return null;
    }
    const path = res.data ?? null;
    if (path) this.told.delete(path);
    if (path && ask !== "never") {
      plc.savedProjectPath = path;
      plc.message = t("Zapisano {0}", path);
      savedFile.show({ name: fileName(path), path, unchanged: false }, t("Projekt zapisany"));
    } else if (!path && ask !== "never") {
      plc.message = t("Nie wybrano pliku. Projekt jest zapisany tylko w aplikacji.");
    }
    if (path) await this.load();
    return path;
  }
}

export const projectFiles = new ProjectFiles();
