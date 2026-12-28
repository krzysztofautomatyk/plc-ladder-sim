/** Project files on the disk: opening, saving and the list of the last ones. */
import { isTauri } from "@tauri-apps/api/core";
import { api } from "../shared/lib/api";
import type { RecentFile } from "../shared/lib/types";
import { parseProjectFile } from "../shared/lib/watchTables";
import { dialogs } from "../shared/stores/dialogs.svelte";
import { plc } from "../shared/stores/plc.svelte";
import { savedFile } from "../shared/stores/savedFile.svelte";

const fileName = (path: string) => path.split(/[\\/]/).at(-1) ?? path;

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
    const res = await api.openProjectFile(path);
    if (!res.ok) {
      plc.message = `Nie udało się otworzyć pliku: ${res.error}`;
      await this.load();
      return false;
    }
    if (!res.data) return false;
    const { path: from, json } = res.data;
    const doc = parseProjectFile(json).project;
    const known = plc.projects.find((p) => p.id === doc?.id);
    if (doc && known && known.savedAt > doc.savedAt) {
      const agreed = await dialogs.confirm({
        title: `Otworzyć „${doc.name}” z pliku?`,
        text: `W aplikacji jest nowsza wersja tego projektu (${new Date(known.savedAt).toLocaleString()}) niż w pliku (${new Date(doc.savedAt).toLocaleString()}). Plik ją zastąpi.`,
        confirmLabel: "Otwórz z pliku",
      });
      if (!agreed) return false;
    }
    const opened = await plc.importProjectJson(json, true);
    if (opened) plc.message = `Otwarto ${fileName(from)}`;
    await this.load();
    return opened;
  }

  /** Writes the open project into its file. A project without one asks for a place. */
  async write(ask: "always" | "if_new" | "never"): Promise<string | null> {
    if (!this.here) return null;
    const doc = plc.buildProjectFile();
    const res = await api.writeProjectFile(JSON.stringify(doc), ask);
    if (!res.ok) {
      savedFile.fail(`${doc.name}.plcproj`, res.error ?? "");
      return null;
    }
    const path = res.data ?? null;
    if (path && ask !== "never") {
      plc.savedProjectPath = path;
      plc.message = `Zapisano ${path}`;
      savedFile.show({ name: fileName(path), path, unchanged: false }, "Projekt zapisany");
    } else if (!path && ask !== "never") {
      plc.message = "Nie wybrano pliku. Projekt jest zapisany tylko w aplikacji.";
    }
    if (path) await this.load();
    return path;
  }
}

export const projectFiles = new ProjectFiles();
