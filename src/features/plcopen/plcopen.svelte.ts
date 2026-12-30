/** Projects as PLCopen XML, for CODESYS, OpenPLC and other tools. The work is done in `src-tauri/src/plcopen/`. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { downloadText } from "../../shared/lib/downloadText";
import { createBlankProgram } from "../../shared/project/watchTables";
import { plc } from "../../shared/stores/plc.svelte";
import type { PlcopenFinding, ProjectFile } from "../../shared/types";

interface Told {
  title: string;
  about: string;
  findings: PlcopenFinding[];
}

/** 32 MB, as the reader of XML in the backend. */
const MOST = 32 * 1024 * 1024;

class Plcopen {
  /** What was left out or needs a look, shown once. */
  told = $state.raw<Told | null>(null);
  private busy = false;

  async write() {
    if (this.busy) return;
    this.busy = true;
    try {
      const res = await api.exportPlcopen(plc.tiaProject());
      if (!res.ok || !res.data) return void (plc.problem = t("Nie zapisano PLCopen XML: {0}", res.error));
      const { xml, findings, networks } = res.data;
      if (!(await downloadText(`${plc.projectName}.xml`, xml))) return;
      this.tell(t("Zapisano PLCopen XML"), t("Sieci w pliku: {0}", networks), findings);
    } finally {
      this.busy = false;
    }
  }

  /** The file becomes a project of its own; the open one stays. */
  async read(file: File) {
    if (this.busy) return;
    if (file.size > MOST) return void (plc.problem = t("Plik {0} jest za duży", file.name));
    this.busy = true;
    try {
      const res = await api.importPlcopen(await file.text());
      if (!res.ok || !res.data) return void (plc.problem = t("Nie wczytano PLCopen XML: {0}", res.error));
      const { project, findings, networks, skipped } = res.data;
      const doc: ProjectFile = {
        schema: "plc-ladder-sim-project",
        version: 2,
        format: "plcproj",
        id: crypto.randomUUID(),
        savedAt: new Date().toISOString(),
        name: project.name,
        controller: "plc_sim",
        programs: project.programs,
        mainProgramId: project.programs.find((p) => p.kind === "main")!.id,
        program: project.programs.find((p) => p.kind === "program")?.program ?? createBlankProgram(),
        tags: project.tags,
        modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
        memoryConfig: { ...plc.memoryConfig },
        seeds: project.seeds,
        watchTables: [],
        activeWatchTableId: null,
      };
      if (!(await plc.importProjectJson(JSON.stringify(doc)))) return;
      this.tell(t("Wczytano PLCopen XML"), t("Sieci: {0}, pominięte: {1}. Program jest w nowym projekcie; sprawdź go, zanim go uruchomisz.", networks, skipped), findings);
    } finally {
      this.busy = false;
    }
  }

  private tell(title: string, about: string, findings: PlcopenFinding[]) {
    if (findings.length) this.told = { title, about, findings };
    else plc.message = `${title}. ${about}`;
  }
}

export const plcopen = new Plcopen();
