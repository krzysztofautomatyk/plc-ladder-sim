/** The list of projects and saving to disk. */
import { t } from "../../i18n/index.svelte";
import type { LadderTemplate } from "../../ladder/templates";
import { api } from "../../ipc/api";
import { downloadText } from "../../lib/downloadText";
import { programsContent } from "../../project/projectPrograms";
import { SaveQueue } from "../../project/saveQueue";
import type {
  ExerciseProgress,
  LadderProgram,
  MemoryConfig,
  ModbusMapSnapshot,
  PlcProgramUnit,
  PlcSymbol,
  ProjectFile,
  ProjectLayout,
  Seed,
  ThemeMode,
  WatchTable,
  WorkspaceFile,
} from "../../types";
import { watchTablesContent } from "../../project/watchTables";
import { withScene, normalizeProgram } from "./helpers";
import { WatchItems } from "./watchItems.svelte";

export class Catalog extends WatchItems {
  get anyProjectDirty(): boolean {
    return this.programDirty || this.watchDirty;
  }

  // ── Project save / export / import / workspace catalog ──────────────────

  protected layoutSnapshot(): ProjectLayout {
    const layout: ProjectLayout = {
      splitView: this.splitView,
      splitRatio: this.splitRatio,
      watchMode: this.watchMode,
    };
    if (this.watchDock !== "docked") layout.watchDock = this.watchDock;
    if (this.watchWidth !== 360) layout.watchWidth = this.watchWidth;
    if (this.watchDock === "floating") layout.watchFloating = { ...this.watchFloating };
    return layout;
  }

  buildProjectFile(): ProjectFile {
    this.syncProgramLadders();
    const units = $state.snapshot(this.programs) as PlcProgramUnit[];
    const program = normalizeProgram($state.snapshot(this.program) as LadderProgram);
    const tags = $state.snapshot(this.symbols) as PlcSymbol[];
    const modbusMap = $state.snapshot(this.modbusMap) as ModbusMapSnapshot;
    const memoryConfig = $state.snapshot(this.memoryConfig) as MemoryConfig;
    const seeds = $state.snapshot(this.seeds) as Seed[];
    const watchTables = $state.snapshot(this.watchTables) as WatchTable[];
    return {
      schema: "plc-ladder-sim-project",
      version: 2,
      id: this.projectId,
      format: "plcproj",
      savedAt: new Date().toISOString(),
      name: this.projectName,
      ...(this.controller === "siemens" ? { controller: this.controller } : {}),
      programs: units,
      mainProgramId: this.mainProgramId,
      program,
      tags,
      modbusMap,
      memoryConfig,
      seeds,
      watchTables,
      activeWatchTableId: this.selectedWatchTableId,
      layout: this.layoutSnapshot(),
    };
  }

  protected recordProjectDoc(doc: ProjectFile) {
    const id = doc.id;
    if (!id) return;
    const index = this.projects.findIndex((p) => p.id === id);
    if (index >= 0) {
      this.projects = this.projects.map((p, i) =>
        i === index ? doc : p,
      );
    } else {
      this.projects = [...this.projects, doc];
    }
  }

  /** Snapshot the active project (including drafts) into the workspace catalog. */
  syncCurrentIntoCatalog() {
    if (this.activeProjectId === null && this.projects.length > 0) return;
    const existing = this.projects.find((p) => p.id === this.projectId);
    const doc = this.buildProjectFile();
    doc.id = this.projectId;
    doc.name = this.projectName;
    doc.savedAt = this.savedProjectAt || existing?.savedAt || doc.savedAt;
    this.recordProjectDoc(doc);
    this.activeProjectId = this.projectId;
  }

  protected ensureCatalogHasCurrent() {
    const doc = this.buildProjectFile();
    doc.id = this.projectId;
    doc.name = this.projectName;
    if (this.savedProjectAt) doc.savedAt = this.savedProjectAt;
    this.recordProjectDoc(doc);
    this.activeProjectId = this.projectId;
    this.lastProjectId = this.projectId;
    if (!this.favorites.includes(this.projectId)) {
      this.favorites = [...this.favorites, this.projectId];
    }
  }

  protected workspaceSnapshot(): WorkspaceFile {
    return {
      schema: "plc-ladder-sim-workspace",
      version: 1,
      projects: $state.snapshot(this.projects) as ProjectFile[],
      ...(this.unreadableProjects.length ? { unreadable: this.unreadableProjects } : {}),
      favorites: [...this.favorites],
      ...(this.templates.length ? { templates: this.templates } : {}),
      ...(Object.keys(this.exerciseProgress).length ? { exercises: this.exerciseProgress } : {}),
      lastProjectId: this.activeProjectId ?? this.lastProjectId,
      theme: this.theme,
    };
  }

  async persistWorkspace(sync = true): Promise<string | null> {
    if (sync) this.syncCurrentIntoCatalog();
    if (typeof api.saveWorkspace !== "function") return null;
    return this.workspaceSaves.run();
  }

  /** One save after the other: an older state must not come last. */
  protected readonly workspaceSaves = new SaveQueue(() => this.writeWorkspace());

  protected async writeWorkspace(): Promise<string | null> {
    const res = await api.saveWorkspace(JSON.stringify(this.workspaceSnapshot()));
    if (!res.ok) {
      const error = res.error ?? t("save_workspace_file failed");
      this.problem = t("Workspace not saved: {0}", error);
      return error;
    }
    return null;
  }

  protected projectSaves: Promise<unknown> = Promise.resolve();

  /** Save the whole project in the app data folder so the next launch restores it. */
  async saveProject(auto = false): Promise<string | null> {
    const doc = this.buildProjectFile();
    const contentAtStart = programsContent(this.programs);
    const watchAtStart = watchTablesContent(this.watchTables);
    if (typeof api.saveProject !== "function") {
      this.problem = t("Project not saved: save_project_file is unavailable");
      return t("save_project_file unavailable");
    }
    const text = JSON.stringify(doc, null, 2);
    const save = () => api.saveProject(text);
    const saving = this.projectSaves.then(save, save);
    this.projectSaves = saving;
    const res = await saving;
    if (!res.ok) {
      const error = res.error ?? t("save_project_file failed");
      this.problem = auto
        ? t("Auto-save failed: {0}", error)
        : t("Project not saved: {0}", error);
      return error;
    }
    this.savedProjectAt = doc.savedAt;
    this.savedProjectPath = typeof res.data === "string" ? res.data : "";
    this.recordProjectDoc(doc);
    this.activeProjectId = doc.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    // Switching projects reads the list, so without it the project is not saved yet.
    const error = await this.persistWorkspace(false);
    if (error !== null) return error;
    this.savedContent = contentAtStart;
    if (watchTablesContent(this.watchTables) === watchAtStart) this.markWatchSaved();
    this.projectNameAtSave = doc.name;
    this.message = auto ? t("Auto-saved · {0}", doc.name) : t("Project saved · {0}", doc.name);
    return null;
  }

  /** Auto Save from the shell timer: writes only when there is something to save. */
  async autoSaveProject(): Promise<boolean> {
    if (!this.autoSaveEnabled || this.busy || this.applying) return false;
    if (!this.programDirty && !this.watchDirty) return false;
    return (await this.saveProject(true)) === null;
  }

  async saveProjectAs(): Promise<void> {
    const doc = this.buildProjectFile();
    const safeName = (this.projectName || "project").replace(/[^\w.-]+/g, "_");
    const ok = await downloadText(`${safeName}.plcproj`, JSON.stringify(doc, null, 2));
    if (!ok) {
      this.problem = t("Project not saved as: the file could not be saved");
      return;
    }
    this.savedContent = programsContent(this.programs);
    this.markWatchSaved();
    this.savedProjectAt = doc.savedAt;
    this.savedProjectPath = `${safeName}.plcproj`;
    this.projectNameAtSave = doc.name;
    this.recordProjectDoc(doc);
    this.activeProjectId = doc.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    await this.persistWorkspace(false);
    this.message = t("Saved project as {0}.plcproj", safeName);
  }

  /** Keeps the saved networks on disk at once, without the open project's edits. */
  /** Kept with the projects, so a copy of the application data has it too. */
  async saveExercises(progress: ExerciseProgress) {
    this.exerciseProgress = progress;
    await this.persistWorkspace(false);
  }

  async saveTemplates(templates: LadderTemplate[]): Promise<string | null> {
    const before = this.templates;
    this.templates = templates;
    const error = await this.persistWorkspace(false);
    if (error !== null) this.templates = before;
    return error;
  }

  uniqueProjectName(base: string, excludeId?: string): string {
    const names = new Set(
      this.projects
        .filter((p) => p.id !== excludeId)
        .map((p) => p.name.toLowerCase()),
    );
    let name = base;
    let n = 2;
    while (names.has(name.toLowerCase())) {
      name = `${base} (${n})`;
      n += 1;
    }
    return name;
  }

  renameProject(id: string, name: string): boolean {
    const clean = name.trim().slice(0, 80);
    if (!clean) return false;
    const target = this.projects.find((p) => p.id === id);
    if (!target) {
      if (id === this.projectId) {
        this.projectName = clean;
        return true;
      }
      return false;
    }
    if (this.projects.some((p) => p.id !== id && p.name.toLowerCase() === clean.toLowerCase())) {
      this.problem = t("Project name already used: {0}", clean);
      return false;
    }
    target.name = clean;
    if (this.activeProjectId === id || this.projectId === id) {
      this.projectId = id;
      this.projectName = clean;
      this.ensureCatalogHasCurrent();
    }
    void this.persistWorkspace();
    this.message = t("Project renamed · {0}", clean);
    return true;
  }

  toggleFavorite(id: string) {
    if (!this.projects.some((p) => p.id === id)) return;
    if (this.favorites.includes(id)) {
      this.favorites = this.favorites.filter((f) => f !== id);
    } else {
      this.favorites = [...this.favorites, id];
    }
    void this.persistWorkspace();
  }

  /** Drag & drop reorder of favorite projects. */
  reorderFavorite(dragId: string, targetId: string) {
    if (dragId === targetId) return;
    const list = [...this.favorites];
    const from = list.indexOf(dragId);
    const to = list.indexOf(targetId);
    if (from < 0 || to < 0) return;
    const [moved] = list.splice(from, 1);
    if (moved) list.splice(to, 0, moved);
    this.favorites = list;
    void this.persistWorkspace();
  }

  setTheme(theme: ThemeMode) {
    this.theme = theme;
    void this.persistWorkspace();
    this.message = t("Theme: {0}", theme);
  }

  /**
   * Sets the plant and the visualization of a project, both at once, also of one that is
   * not open. An empty text takes one away. False: there is no such project any more.
   */
  setScene(id: string, plant: string, hmi: string): boolean {
    const units = (all: PlcProgramUnit[], main: string | undefined): PlcProgramUnit[] =>
      all.map((p) => (p.id === main ? { ...p, program: { ...p.program, metadata: withScene(p.program.metadata, [plant, hmi]) } } : p));
    if (id === this.activeProjectId) this.programs = units(this.programs, this.mainProgram.id);
    else if (this.projects.some((p) => p.id === id)) {
      this.projects = this.projects.map((p) => {
        if (p.id !== id) return p;
        const main = (p.programs ?? []).find((u) => u.kind === "main")?.id ?? p.mainProgramId;
        return { ...p, programs: units(p.programs ?? [], main) };
      });
    } else return false;
    void this.persistWorkspace();
    return true;
  }
}
