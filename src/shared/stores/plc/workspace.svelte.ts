/** Opening, importing, creating and deleting projects. */
import { messages } from "../messages.svelte";
import { t } from "../../i18n/index.svelte";
import { formatAddress, setNotation } from "../../ladder/address/addressFormat";
import { parseProgress } from "../../project/exerciseProgress";
import { parseTemplates } from "../../ladder/templates";
import { api } from "../../ipc/api";
import {
  createMainProgram,
  createUserProgram,
  defaultActiveProgramId,
  flattenProjectPrograms,
  migrateLegacyProgram,
  normalizeProgramUnits,
  programsContent,
  stableProjectId,
} from "../../project/projectPrograms";
import { createStarterProjects } from "../../samples/sampleProjects";
import type {
  Controller,
  ModbusMapSnapshot,
  ProjectFile,
  ThemeMode,
  TiaProject,
  WatchTable,
  WatchViewMode,
  WorkspaceFile,
} from "../../types";
import {
  DEFAULT_MEMORY_CONFIG,
  SIEMENS_MEMORY_CONFIG,
  createWatchTable,
  normalizeLayout,
  parseProjectFile,
} from "../../project/watchTables";
import { unsaved } from "../unsaved.svelte";
import { errorDetail, normalizeProgram, programContent, SCENE } from "./helpers";
import { Loading } from "./loading.svelte";

export class Workspace extends Loading {
  /** With `replace` the file is the project itself and not a copy of it. */
  async importProjectJson(text: string, replace = false): Promise<boolean> {
    const parsed = parseProjectFile(text);
    if (parsed.error || !parsed.project) {
      this.problem = t("Project not imported. {0}", parsed.error ?? t("invalid project file"));
      return false;
    }
    if (!(await unsaved.confirmDiscard(["program", "tags", "modbusMap", "allocation", "watchTables", "blocks"]))) {
      return false;
    }
    const doc = parsed.project;
    // Never overwrite an existing project with an imported file that happens to
    // reuse its id: import becomes a separate independent project.
    if (!replace && this.projects.some((p) => p.id === doc.id)) {
      doc.name = this.uniqueProjectName(`${doc.name} (imported)`);
      doc.id = stableProjectId(
        doc.name,
        new Date().toISOString() + Math.random().toString(36),
      );
    }
    if (this.activeProjectId && this.activeProjectId !== doc.id) {
      this.syncCurrentIntoCatalog();
    }
    const errors = await this.restoreProjectFile(doc);
    if (errors.length) {
      this.problem = t("Project import: {0}", errors.join(" · "));
      return false;
    }
    this.savedProjectAt = doc.savedAt;
    this.savedProjectPath = "";
    this.ensureCatalogHasCurrent();
    await this.persistWorkspace(false);
    this.message = this.withRestoreWarnings(t("Imported project: {0}", doc.name));
    return true;
  }

  async importProjectFile(file: File): Promise<boolean> {
    return this.importProjectJson(await file.text());
  }

  /** Put the whole project from a saved or imported file into the app and PLC. */
  protected restoreWarnings: string[] = [];

  protected withRestoreWarnings(text: string): string {
    if (!this.restoreWarnings.length) return text;
    return `${text} · ${this.restoreWarnings.join(" · ")}`;
  }

  protected async restoreProjectFile(doc: ProjectFile): Promise<string[]> {
    this.restoreWarnings = [];
    const isRunning = () => this.status?.running || this.status?.run_state === "run";
    if (isRunning()) await this.stop();
    if (isRunning()) return [t("Symulacja nie zatrzymała się, więc nic nie zmieniono.")];

    const units = Array.isArray(doc.programs) && doc.programs.length
      ? normalizeProgramUnits(doc.programs, doc.mainProgramId)
      : migrateLegacyProgram(normalizeProgram(doc.program), doc.name);
    const controller = doc.controller ?? "plc_sim";
    const flattened = flattenProjectPrograms(
      units.programs,
      doc.name,
      units.mainProgramId,
      controller === "siemens",
    );

    // Put the editor state in first: a saved project with a bad/cyclic call graph
    // or a program the compiler refuses must open so the error can be fixed, not
    // lock the user out of their project.
    // Before the program: its addresses are shown in this notation.
    setNotation(controller);
    this.controller = controller;
    this.projectId = doc.id ?? stableProjectId(doc.name, doc.savedAt);
    this.projectName = doc.name;
    this.programs = units.programs;
    this.mainProgramId = units.mainProgramId;
    this.syncProgramLadders();
    this.activeProgramId = defaultActiveProgramId(this.programs);
    this.savedContent = programsContent(this.programs);
    this.selectedRungId = this.program.rungs[0]?.id ?? null;
    this.selectedBranch = null;
    this.selectedParallel = null;
    this.activeElements.clear();
    this.activeRungs.clear();
    this.compileError = null;

    if (!flattened.program) {
      this.acceptedContent = null;
      this.compileError = {
        text: t("Program call graph: {0}", flattened.errors.join("; ") || t("invalid program graph")),
        rungIds: [],
      };
      this.restoreWarnings.push(this.compileError.text);
    } else {
      const program = normalizeProgram(flattened.program);
      const res = await api.updateProgram(program);
      if (res.ok) {
        this.acceptedContent = this.isMultiProgram ? null : programContent(this.program);
        this.applyProgramInfo(res.data);
      } else {
        this.acceptedContent = null;
        const text = t("Program: {0}", res.error ?? t("update_program failed"));
        this.compileError = { text, rungIds: [] };
        this.restoreWarnings.push(text);
      }
    }

    if (typeof api.setMemoryConfig === "function") {
      const cfg = await api.setMemoryConfig(doc.memoryConfig);
      if (cfg.ok && cfg.data) {
        this.memoryConfig = cfg.data.config;
        this.memoryLimits = cfg.data.limits;
        this.registerPool = cfg.data.register_pool;
      } else if (!cfg.ok) {
        this.restoreWarnings.push(t("Alokacja: {0}", cfg.error ?? t("set_memory_config failed")));
      }
    } else {
      this.memoryConfig = { ...doc.memoryConfig };
    }

    if (typeof api.resetMemory === "function") {
      const cleared = await api.resetMemory();
      if (cleared.ok && cleared.data) {
        this.memory = cleared.data;
        this.forces = [];
        this.applyEngineState(cleared.data);
      } else if (!cleared.ok) {
        this.restoreWarnings.push(t("Pamięć: {0}", cleared.error ?? t("reset failed")));
      }
    }
    for (const seed of doc.seeds ?? []) {
      const error = await this.setSeed(seed);
      if (error) this.restoreWarnings.push(`${formatAddress(seed)}: ${error}`);
    }
    this.seeds = (doc.seeds ?? []).map((s) => ({ ...s }));

    const tags = (doc.tags ?? []).map((t) => ({ ...t }));
    const symRes = await api.setSymbols(tags);
    if (symRes.ok) {
      this.takeSymbols(symRes.data?.symbols ?? tags);
      unsaved.reload("tags");
    } else {
      this.restoreWarnings.push(t("Tagi: {0}", symRes.error ?? t("set_symbols failed")));
    }

    const mapRes = await api.setModbusMap($state.snapshot(doc.modbusMap) as ModbusMapSnapshot);
    if (mapRes.ok) {
      this.modbusMap = mapRes.data ?? doc.modbusMap;
      unsaved.reload("modbusMap");
    } else {
      this.restoreWarnings.push(t("Mapa Modbus: {0}", mapRes.error ?? t("set_modbus_map failed")));
    }

    const layout = normalizeLayout(doc.layout);
    this.splitView = layout.splitView;
    this.splitRatio = layout.splitRatio;
    this.watchMode = layout.watchMode ?? "edit";
    this.watchDock = layout.watchDock ?? "docked";
    this.watchWidth = layout.watchWidth ?? 360;
    this.watchFloating = layout.watchFloating ?? { x: 80, y: 80, width: 420, height: 640 };
    this.setWatchTables(doc.watchTables, doc.activeWatchTableId, false);
    this.savedProjectAt = doc.savedAt;
    this.savedProjectPath = "";
    this.projectNameAtSave = doc.name;
    this.activeProjectId = this.projectId;
    this.lastProjectId = this.projectId;
    this.historyEpoch += 1;
    unsaved.reload("allocation");
    // Nothing opens by itself: the user picks a program from the tree.
    this.view = "none";
    return [];
  }

  /** Why the saved work did not come back; empty when there was none. */
  protected restoreProblem = "";

  protected restoreFailed(text: string): false {
    this.restoreProblem = text;
    this.problem = text;
    return false;
  }

  protected parseWorkspaceText(text: string): WorkspaceFile | null {
    let raw: unknown;
    try {
      raw = JSON.parse(text);
    } catch {
      return null;
    }
    if (!raw || typeof raw !== "object") return null;
    const r = raw as Partial<WorkspaceFile>;
    if (r.schema !== "plc-ladder-sim-workspace" || !Array.isArray(r.projects)) return null;
    const projects: ProjectFile[] = [];
    const unreadable: unknown[] = [];
    const ids = new Set<string>();
    // A newer version may read what an older one could not.
    for (const item of [...r.projects, ...(Array.isArray(r.unreadable) ? r.unreadable : [])]) {
      const parsed = parseProjectFile(JSON.stringify(item));
      if (parsed.error || !parsed.project) {
        unreadable.push(item);
        continue;
      }
      const id = parsed.project.id ?? stableProjectId(parsed.project.name, parsed.project.savedAt);
      parsed.project.id = id;
      if (ids.has(id)) continue;
      ids.add(id);
      projects.push(parsed.project);
    }
    if (!projects.length && !unreadable.length) return null;
    const favorites = Array.isArray(r.favorites)
      ? r.favorites.filter((id): id is string => typeof id === "string" && ids.has(id))
      : [];
    const last =
      typeof r.lastProjectId === "string" && ids.has(r.lastProjectId)
        ? r.lastProjectId
        : (projects[0]?.id ?? null);
    const theme: ThemeMode =
      r.theme === "light" || r.theme === "dark" || r.theme === "system" ? r.theme : "system";
    return {
      schema: "plc-ladder-sim-workspace",
      version: 1,
      projects,
      unreadable,
      favorites,
      opened: Object.fromEntries(Object.entries(r.opened ?? {}).filter(([id, at]) => ids.has(id) && typeof at === "string")),
      templates: parseTemplates(r.templates),
      exercises: parseProgress(r.exercises),
      lastProjectId: last,
      theme,
    };
  }

  protected async tryRestoreWorkspace(): Promise<boolean> {
    if (typeof api.loadWorkspace !== "function") return false;
    let res;
    try {
      res = await api.loadWorkspace();
    } catch (e) {
      return this.restoreFailed(t("Saved workspace could not be read{0}", errorDetail(String(e))));
    }
    if (!res.ok) return this.restoreFailed(t("Saved workspace could not be read{0}", errorDetail(res.error)));
    if (!res.data) return false;
    const ws = this.parseWorkspaceText(res.data);
    if (!ws) return this.restoreFailed(t("Saved workspace could not be read. A copy is in the backups folder of the application data."));
    this.unreadableProjects = ws.unreadable ?? [];
    const lost = this.unreadableText();
    const target = ws.projects.find((p) => p.id === ws.lastProjectId) ?? ws.projects[0];
    this.projects = ws.projects;
    this.favorites = ws.favorites;
    this.openedAt = ws.opened ?? {};
    this.templates = parseTemplates(ws.templates);
    this.exerciseProgress = ws.exercises ?? {};
    this.theme = ws.theme ?? "system";
    if (!target) return this.restoreFailed(lost);
    const errors = await this.restoreProjectFile(target);
    if (errors.length) return this.restoreFailed(t("Workspace restored with errors: {0}", errors.join(" · ")));
    this.activeProjectId = target.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    this.tell(this.withRestoreWarnings([t("Restored workspace · {0}", target.name), lost].filter(Boolean).join(" · ")), !!lost);
    return true;
  }

  protected unreadableText(): string {
    const names = this.unreadableProjects.map((p) => (p as { name?: unknown } | null)?.name).filter((n) => typeof n === "string");
    const count = this.unreadableProjects.length;
    return count ? t("{0} project(s) could not be read and stay in the workspace file{1}", count, errorDetail(names.join(", "))) : "";
  }

  protected async tryRestoreSavedProject(): Promise<boolean> {
    // The list of projects is there, so one old project must not take its place.
    if (this.projects.length) return false;
    if (typeof api.loadSavedProject !== "function") return false;
    let res;
    try {
      res = await api.loadSavedProject();
    } catch {
      return false;
    }
    if (!res.ok || !res.data) return false;
    const parsed = parseProjectFile(res.data);
    if (parsed.error || !parsed.project) {
      this.problem = t("Saved project could not be read: {0}", parsed.error ?? t("invalid file"));
      return false;
    }
    const errors = await this.restoreProjectFile(parsed.project);
    if (errors.length) {
      this.problem = t("Saved project restored with errors: {0}", errors.join(" · "));
      return false;
    }
    this.savedProjectPath = "";
    this.ensureCatalogHasCurrent();
    this.message = this.withRestoreWarnings(t("Restored saved project · {0}", parsed.project.name));
    return true;
  }

  protected async seedWorkspaceCatalog() {
    const current = this.buildProjectFile();
    current.id = this.projectId;
    current.name = this.projectName;
    const starters = createStarterProjects().filter((p) => p.id !== current.id);
    const transport = starters.find((p) => p.name === "Transport 5 Stations");
    const demo = starters.find((p) => p.name === "Demo Start Stop");
    const ordered: ProjectFile[] = [];
    if (transport) ordered.push(transport);
    ordered.push(current);
    if (demo) ordered.push(demo);
    for (const extra of starters) if (!ordered.some((p) => p.id === extra.id)) ordered.push(extra);
    this.projects = ordered;
    this.favorites = ordered.map((p) => p.id!).filter(Boolean);
    this.activeProjectId = current.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    await this.persistWorkspace(false);
  }

  /** The very first start: the examples are in the list, and the page of the beginning says where to go. */
  protected greet() {
    this.activeProjectId = null;
    this.view = "none";
    // What the preparing of the examples has told is nothing for a new user.
    messages.clear();
  }

  /** Open another project from favorites/catalog without losing the current one. */
  async openProject(id: string): Promise<boolean> {
    if (id === this.activeProjectId) return true;
    if (this.busy) return false;
    const target = this.projects.find((p) => p.id === id);
    if (!target) {
      this.problem = t("Project not found: {0}", id);
      return false;
    }
    this.syncCurrentIntoCatalog();
    const persisted = await this.persistWorkspace(false);
    if (persisted) return false;
    const errors = await this.restoreProjectFile($state.snapshot(target) as ProjectFile);
    if (errors.length) {
      this.problem = t("Project switch failed: {0}", errors.join(" · "));
      return false;
    }
    this.activeProjectId = target.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    this.noteOpened(this.activeProjectId);
    this.message = this.withRestoreWarnings(t("Project opened · {0}", target.name));
    await this.persistWorkspace();
    return true;
  }

  /** A copy of a project in the list, without opening it. Its id, or null when it was not kept. */
  async keepCopy(id: string, name: string): Promise<string | null> {
    const source = id === this.activeProjectId ? this.buildProjectFile() : this.projects.find((p) => p.id === id);
    if (!source) return null;
    const copy = JSON.parse(JSON.stringify(source)) as ProjectFile;
    copy.name = this.uniqueProjectName(name);
    copy.id = stableProjectId(copy.name, new Date().toISOString() + Math.random().toString(36));
    this.projects = [...this.projects, copy];
    if (!(await this.persistWorkspace(false))) return copy.id;
    this.projects = this.projects.filter((p) => p.id !== copy.id);
    return null;
  }

  /** Duplicate a project (catalog entry and every PLC program/tag/table/map). */
  async duplicateProject(id: string, name?: string): Promise<string | null> {
    const source =
      this.projects.find((p) => p.id === id) ??
      (this.projectId === id ? this.buildProjectFile() : null);
    if (!source) return null;
    const copy = JSON.parse(JSON.stringify(source)) as ProjectFile;
    const newName = this.uniqueProjectName(name?.trim() || `${source.name} (copy)`);
    copy.id = stableProjectId(newName, new Date().toISOString() + Math.random().toString(36));
    copy.name = newName;
    copy.savedAt = new Date().toISOString();
    this.projects = [...this.projects, copy];
    const opened = await this.openProject(copy.id);
    if (!opened) {
      this.projects = this.projects.filter((p) => p.id !== copy.id);
      return null;
    }
    this.message = t("Project duplicated · {0}", newName);
    return copy.id;
  }

  async deleteProject(id: string): Promise<boolean> {
    const target = this.projects.find((p) => p.id === id);
    if (!target) return false;
    const wasActive = this.activeProjectId === id;
    this.projects = this.projects.filter((p) => p.id !== id);
    this.favorites = this.favorites.filter((f) => f !== id);
    if (this.lastProjectId === id) this.lastProjectId = null;
    if (wasActive) {
      this.activeProjectId = null;
      const next = this.projects[0];
      if (next) {
        const errors = await this.restoreProjectFile($state.snapshot(next) as ProjectFile);
        if (errors.length) this.problem = t("Project restored with errors: {0}", errors.join(" · "));
        else {
          this.activeProjectId = next.id ?? this.projectId;
          this.lastProjectId = this.activeProjectId;
        }
      }
    }
    await this.persistWorkspace(false);
    this.message = t("Project deleted · {0}", target.name);
    return true;
  }

  /** Close the active project view; the project stays in the workspace catalog. */
  async closeProject() {
    if (this.projects.length && this.activeProjectId) {
      this.syncCurrentIntoCatalog();
      await this.persistWorkspace(false);
    }
    this.activeProjectId = null;
    this.lastProjectId = null;
    this.setView("none");
    this.message = t("Project closed");
  }

  /**
   * Puts a program from TIA Portal into the open project. The Modbus map and the
   * watch tables stay; a copy of the project as it was goes into the catalog.
   */
  async replaceFromTia(content: TiaProject): Promise<string | null> {
    if (this.controller !== "siemens") return t("Otwarty projekt nie jest projektem Siemens.");
    const before = this.buildProjectFile();
    // The imported project to look at stays with this one, and so does its simulation.
    const kept = Object.entries(this.mainProgram.program.metadata ?? {}).filter(([key]) => key === "tia:mirror" || SCENE.includes(key));
    const programs = content.programs.map((p) =>
      kept.length && p.kind === "main" ? { ...p, program: { ...p.program, metadata: { ...p.program.metadata, ...Object.fromEntries(kept) } } } : p,
    );
    const doc: ProjectFile = {
      ...before,
      programs,
      program: content.programs.find((p) => p.kind === "program")?.program ?? content.programs[0]!.program,
      tags: content.tags,
      seeds: content.seeds,
      memoryConfig: { ...SIEMENS_MEMORY_CONFIG },
    };
    const name = this.uniqueProjectName(`${before.name} (przed TIA)`);
    const copy = { ...before, id: stableProjectId(name, new Date().toISOString()), name };
    this.projects = [...this.projects, copy];
    const errors = await this.restoreProjectFile(doc);
    if (errors.length) {
      this.projects = this.projects.filter((p) => p !== copy);
      return errors.join(" · ");
    }
    this.syncCurrentIntoCatalog();
    await this.persistWorkspace();
    this.message = this.withRestoreWarnings(t("Pobrano z TIA Portal · poprzedni stan: {0}", name));
    return null;
  }

  async newProject(
    name?: string,
    controller: Controller = "plc_sim",
    content?: TiaProject,
    watchTable: WatchTable = createWatchTable("Watch_Force_1", 4),
    watchMode: WatchViewMode = "edit",
  ) {
    const siemens = controller === "siemens";
    if (this.projects.length > 0 || this.activeProjectId) this.syncCurrentIntoCatalog();
    const base = (name?.trim() || "New_Project").slice(0, 80);
    const projectName = this.uniqueProjectName(base);
    const newId = stableProjectId(projectName, new Date().toISOString() + Math.random().toString(36));
    const programId = `${newId}_prog_1`;
    const unit = createUserProgram(siemens ? "FC_1" : "Program_1", [], { id: programId });
    const main = createMainProgram([programId]);
    const now = new Date().toISOString();
    const doc: ProjectFile = {
      schema: "plc-ladder-sim-project",
      version: 2,
      id: newId,
      format: "plcproj",
      savedAt: now,
      name: projectName,
      ...(siemens ? { controller } : {}),
      programs: content?.programs ?? [main, unit],
      mainProgramId: main.id,
      program: unit.program,
      tags: content?.tags ?? [],
      modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
      memoryConfig: { ...(siemens ? SIEMENS_MEMORY_CONFIG : DEFAULT_MEMORY_CONFIG) },
      seeds: content?.seeds ?? [],
      watchTables: [watchTable],
      activeWatchTableId: null,
      layout: { splitView: false, splitRatio: 0.55, watchMode },
    };
    doc.activeWatchTableId = doc.watchTables[0]?.id ?? null;
    this.projects = [...this.projects, doc];
    const persisted = await this.persistWorkspace(false);
    if (persisted) {
      this.projects = this.projects.filter((p) => p.id !== newId);
      return;
    }
    const errors = await this.restoreProjectFile(doc);
    if (errors.length) {
      this.projects = this.projects.filter((p) => p.id !== newId);
      await this.persistWorkspace(false);
      this.problem = t("New project failed: {0}", errors.join(" · "));
      return;
    }
    this.activeProjectId = newId;
    this.lastProjectId = newId;
    this.projectBefore = null;
    this.savedProjectAt = "";
    this.savedProjectPath = "";
    await this.persistWorkspace();
    this.message = t("New project created · {0}", projectName);
  }
}
