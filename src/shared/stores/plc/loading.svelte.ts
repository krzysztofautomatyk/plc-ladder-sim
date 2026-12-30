/** Putting a whole program into the simulator, and exports. */
import { t } from "../../i18n/index.svelte";
import { formatAddress } from "../../ladder/address/addressFormat";
import { withNumbers } from "../../project/siemensBlocks";
import { api } from "../../ipc/api";
import { createDemoProgram } from "../../samples/demoProgram";
import { downloadText } from "../../lib/downloadText";
import { mergeTags } from "../../project/mergeTags";
import {
  defaultActiveProgramId,
  normalizeProgramUnits,
  programsContent,
} from "../../project/projectPrograms";
import type {
  LadderProgram,
  ModbusMapSnapshot,
  PlcProgramUnit,
  PlcSymbol,
  ProjectParts,
  Seed,
  TiaProject,
} from "../../types";
import { normalizeWatchTables } from "../../project/watchTables";
import { createWaterTankModbusMap } from "../../samples/waterTankModbusMap";
import {
  WATER_TANK_MEMORY_SEED,
  createWaterTankProgram,
  createWaterTankSymbols,
} from "../../samples/waterTankProgram";
import { unsaved } from "../unsaved.svelte";
import type { UnsavedId } from "../unsaved.svelte";
import {
  errorDetail,
  withScene,
  waterTankSeeds,
  normalizeProgram,
  programContent,
  APART,
} from "./helpers";
import { Catalog } from "./catalog.svelte";

export class Loading extends Catalog {
  /**
   * The user's explicit "apply map and allow writes". A map that cannot be saved
   * must not open the write gate or start the server on the previous map.
   */
  async applyWaterTankMap() {
    if (!(await unsaved.confirmDiscard(["modbusMap"]))) return;
    const mapErr = await this.saveModbusMap(createWaterTankModbusMap());
    if (mapErr) {
      this.problem = t("Błąd mapy Modbus (zapis i serwer bez zmian): {0}", mapErr);
      return;
    }
    unsaved.reload("modbusMap");
    const writeErr = await this.setModbusWriteEnabled(true);
    const startErr = this.modbus.running ? null : await this.startModbus();

    const st = await api.getModbusStatus();
    let state = t("Modbus status unavailable: {0}", st.error ?? t("get_modbus_status failed"));
    if (st.ok && st.data) {
      this.modbus = st.data;
      state = this.modbusStateText(st.data);
    }
    this.tell([t("Mapa HR100–150"), state, writeErr, startErr].filter(Boolean).join(" · "), !!(writeErr || startErr));
  }

  async loadDemo() {
    if (!(await unsaved.confirmDiscard(["program"]))) return;
    const res = await api.loadDemo();
    if (res.ok) {
      this.applyProgramInfo(res.data);
      this.showLoadedProgram(createDemoProgram());
      // The TypeScript copy is not the backend's program until it is read back.
      this.acceptedContent = null;
      this.savedProjectAt = "";
      this.savedProjectPath = "";
      this.projectNameAtSave = "";
      this.message = t("Demo program loaded");
      await this.refreshProgramFromBackend();
    } else {
      const retry = await this.replaceProgram(createDemoProgram());
      if (retry.ok) this.message = t("Demo program loaded");
      else this.problem = t("Demo load failed: {0}", retry.error ?? res.error ?? t("update_program failed"));
    }
  }

  /**
   * Dual-pump wet-well project + process-image seeds.
   * Always switches UI to ladder and replaces Demo_Start_Stop.
   * See docs/WATER_TANK_PUMP_STATION.md
   */
  async loadWaterTank() {
    const lost: UnsavedId[] = ["program", "tags"];
    // The map is replaced only while SCADA writes are off, and the gate changes
    // only through this store.
    if (!this.modbus.write_enabled) lost.push("modbusMap");
    if (!(await unsaved.confirmDiscard(lost))) return;
    this.view = "ladder";
    await this.installWaterTank();
  }

  /** The load itself, without a question. */
  protected async installWaterTank() {
    this.busy = true;
    this.message = t("Loading Water_Tank_Dual_Pump…");
    try {
      if (this.status?.running || this.status?.run_state === "run") {
        await this.stop();
      }
      // Fresh object so Svelte 5 always re-renders the canvas (38 networks).
      const prog = normalizeProgram(createWaterTankProgram());
      const res = await api.updateProgram(prog);
      if (!res.ok) {
        this.problem = t("Water tank COMPILE ERROR: {0}", res.error ?? t("update_program failed"));
        this.busy = false;
        return;
      }
      this.showLoadedProgram(prog);
      this.selectedRungId = prog.rungs[0]?.id ?? null;
      this.selectedBranch = null;
      this.selectedParallel = null;
      this.activeElements.clear();
      this.activeRungs.clear();
      this.applyProgramInfo(res.data);
      this.savedProjectAt = "";
      this.savedProjectPath = "";
      this.projectNameAtSave = "";

      await this.seedWaterTankMemory();
      this.seeds = waterTankSeeds();
      const tags = createWaterTankSymbols();
      const symRes = await api.setSymbols(tags);
      let tagError: string | null = null;
      if (symRes.ok) {
        // No data in browser mock mode.
        this.takeSymbols(symRes.data?.symbols ?? tags);
        unsaved.reload("tags");
      } else {
        tagError = t("PLC tags not replaced: {0}", symRes.error ?? t("set_symbols failed"));
      }
      if (this.watchAutoGenerated) this.resetWatchTablesForSymbols(this.symbols);

      // Dedicated SCADA map (HR100–150). The server and the write gate need the
      // user's explicit consent, so loading a project never changes them. An
      // enabled write gate means that a client may be using the current map, so
      // a project load must not swap it, nor may it when the state is unknown.
      // The status is read directly: refreshModbus() would overwrite the saved
      // map in browser mock mode.
      const st = await api.getModbusStatus();
      // The toolbar shows about 50 characters, so the map outcome goes first.
      let mapOutcome: string;
      let mbState: string | null = null;
      let mapErr: string | null = null;
      if (st.ok && st.data) {
        this.modbus = st.data;
        mbState = this.modbusStateText(st.data);
        if (st.data.write_enabled) {
          mapOutcome = t("Modbus map kept (writes ON) → Mapa rejestrów");
        } else {
          mapErr = await this.saveModbusMap(createWaterTankModbusMap());
          if (!mapErr) unsaved.reload("modbusMap");
          mapOutcome = t("Modbus map replaced: HR100–150");
        }
      } else {
        mapOutcome = t("Modbus map kept · Modbus status unavailable: {0}", st.error ?? t("get_modbus_status failed"));
      }
      const outcome = mapErr
        ? t("Water tank loaded · Modbus map error: {0}", mapErr)
        : [mapOutcome, prog.name, t("{0} nets", prog.rungs.length), mbState, t("200/700/800 cm")]
            .filter(Boolean)
            .join(" · ");
      this.tell(tagError ? `${tagError} · ${outcome}` : outcome, !!tagError);
    } catch (e) {
      this.problem = t("Water tank load failed: {0}", e instanceof Error ? e.message : String(e));
    } finally {
      this.busy = false;
    }
  }

  /**
   * Puts in a project that an AI client has proposed and the user has accepted.
   * `null` when the user keeps unsaved edits, otherwise what went wrong. A new
   * program stops the simulation; RUN stays with the user. `clearMemory` gives a
   * new program the zeros that its test started from.
   */
  async applyProject(parts: ProjectParts, clearMemory = false): Promise<string[] | null> {
    const lost: UnsavedId[] = [];
    if (parts.program) lost.push("program");
    if (parts.tags) lost.push("tags");
    if (parts.map) lost.push("modbusMap");
    if (!(await unsaved.confirmDiscard(lost))) return null;

    const errors: string[] = [];
    const before: ProjectParts = {
      // A copy: the objects in the store go on being edited.
      program: $state.snapshot(this.program) as LadderProgram,
      tags: $state.snapshot(this.symbols) as PlcSymbol[],
      seeds: [],
      map: $state.snapshot(this.modbusMap) as ModbusMapSnapshot,
    };
    // Not `busy`, which the steps below set and clear for themselves.
    this.applying = true;
    try {
      if (parts.program) {
        const isRunning = () => this.status?.running || this.status?.run_state === "run";
        if (isRunning()) await this.stop();
        if (isRunning()) return [t("Symulacja nie zatrzymała się, więc nic nie zmieniono.")];
        const program = normalizeProgram($state.snapshot(parts.program) as LadderProgram);
        const res = await this.replaceProgram(program);
        // Tags and values belong to the program, so nothing else is changed.
        if (!res.ok) return [t("Program: {0}", res.error ?? t("update_program failed"))];
        this.selectedRungId = program.rungs[0]?.id ?? null;
        this.projectBefore = before;
        if (clearMemory) {
          const cleared = await api.resetMemory();
          if (!cleared.ok) errors.push(t("Pamięć: {0}", cleared.error ?? t("reset failed")));
          else this.forces = [];
        }
      }
      for (const seed of parts.seeds) {
        const error = await this.setSeed(seed);
        if (error) errors.push(`${formatAddress(seed)}: ${error}`);
      }
      if (parts.tags) {
        // A client does not know the attributes for HMI, so those of the same tag stay.
        const more = new Map(this.symbols.map((s) => [s.name.toLowerCase(), s.siemens]));
        const sent = parts.tags.map((t) => {
          const siemens = t.siemens ?? more.get(t.name.toLowerCase());
          return siemens ? { ...t, siemens } : t;
        });
        const tags = parts.program ? sent : mergeTags(this.symbols, sent);
        const error = await this.saveSymbols($state.snapshot(tags) as PlcSymbol[]);
        if (error) errors.push(t("Tagi: {0}", error));
        else unsaved.reload("tags");
      }
      if (parts.map) {
        const error = await this.saveModbusMap($state.snapshot(parts.map) as ModbusMapSnapshot);
        if (error) errors.push(t("Mapa Modbus: {0}", error));
        else unsaved.reload("modbusMap");
      }
      if (parts.program) {
        this.seeds = $state.snapshot(parts.seeds) as Seed[];
        if (this.watchAutoGenerated) this.resetWatchTablesForSymbols(this.symbols);
        this.savedProjectAt = "";
        this.savedProjectPath = "";
      } else if (parts.seeds.length) {
        const merged = new Map(this.seeds.map((s) => [`${s.area}:${s.index}`, s] as const));
        for (const seed of parts.seeds) merged.set(`${seed.area}:${seed.index}`, { ...seed });
        this.seeds = [...merged.values()];
      }
      return errors;
    } finally {
      this.applying = false;
    }
  }

  /** Puts back what `applyProject` replaced last. */
  async restoreProject() {
    const before = this.projectBefore;
    if (!before) return;
    const errors = await this.applyProject(before);
    if (errors === null) return;
    if (errors.length === 0) this.projectBefore = null;
    this.tell(errors.length === 0 ? t("Przywrócono poprzedni projekt") : errors.join(" · "), errors.length > 0);
  }

  /** Seed holdings/discretes for the wet-well simulation (safe after reset). */
  async seedWaterTankMemory() {
    for (const [addr, val] of Object.entries(WATER_TANK_MEMORY_SEED.holdings)) {
      await this.setHolding(Number(addr), val);
    }
    for (const [addr, val] of Object.entries(WATER_TANK_MEMORY_SEED.discretes)) {
      const a = Number(addr);
      const r = await api.setDiscrete(a, val);
      if (r.ok) {
        const next = [...this.memory.discrete_inputs];
        while (next.length <= a) next.push(false);
        next[a] = val;
        this.memory = { ...this.memory, discrete_inputs: next };
      }
    }
  }

  /**
   * The file holds what the editor shows. The backend writes it only when it has
   * the same program, so that its audit entry carries the hash of this file.
   */
  async exportJson() {
    const filename = `${this.program.name}.json`;
    const content = programContent(this.program);
    const unitsAtStart = programsContent(this.programs);
    const editorText = JSON.stringify(this.program, null, 2);
    if (content === this.acceptedContent) {
      const res = await api.exportJson();
      const fromBackend = res.ok && res.data ? res.data : null;
      if (!(await downloadText(filename, fromBackend ?? editorText))) return this.notExported();
      this.message = fromBackend ? t("Exported program JSON") : t("Exported program JSON (client)");
    } else {
      // A file that Import would refuse is no way back to this program.
      const check = await api.checkProgram(normalizeProgram(this.program));
      if (!(await downloadText(filename, editorText))) return this.notExported();
      if (!check.ok) {
        this.problem = t("Exported editor program · Import refuses this file until the program is fixed{0}", errorDetail(check.error));
        return;
      }
      this.problem = t("Exported editor program · not loaded into the PLC");
    }
    this.savedContent = unitsAtStart;
  }

  /** The program stays unsaved, so that closing the app still asks about it. */
  protected notExported() {
    this.problem = t("Program not exported: the file could not be saved");
  }

  async importJsonFile(file: File) {
    if (!(await unsaved.confirmDiscard(["program"]))) return;
    const text = await file.text();
    const res = await api.importJson(text);
    if (res.ok) {
      this.applyProgramInfo(res.data);
      this.showLoadedProgram(normalizeProgram(JSON.parse(text) as LadderProgram));
      this.savedProjectAt = "";
      this.savedProjectPath = "";
      this.projectNameAtSave = "";
      this.message = t("Imported program");
    } else {
      let parsed: LadderProgram;
      try {
        parsed = normalizeProgram(JSON.parse(text) as LadderProgram);
      } catch {
        this.problem = t("Program not imported. Choose a valid program JSON file.{0}", errorDetail(res.error));
        return;
      }
      const retry = await this.replaceProgram(parsed);
      if (retry.ok) this.message = t("Imported program (client parse)");
      else this.problem = t("Import failed: {0}", retry.error ?? res.error ?? t("update_program failed"));
    }
  }

  async exportBytecode() {
    const res = await api.exportBytecode();
    if (res.ok && res.data) {
      const saved = await downloadText(`${this.program.name}.bc.hex`, res.data);
      this.tell(saved ? t("Exported bytecode (hex)") : t("Bytecode not exported"), !saved);
    } else {
      this.problem = res.error ?? t("bytecode export failed");
    }
  }

  /** Compact editor state used by the toolbar Undo/Redo history. */
  editorSnapshot(): string {
    // The plant, the visualization and the blocks of Siemens have a history of their own.
    const programs = ($state.snapshot(this.programs) as PlcProgramUnit[]).map((p) =>
      APART.some((key) => p.program.metadata?.[key] !== undefined) ? { ...p, program: { ...p.program, metadata: withScene(p.program.metadata, [], APART) } } : p,
    );
    return JSON.stringify({
      programs,
      mainProgramId: this.mainProgramId,
      activeProgramId: this.activeProgramId,
      watchTables: $state.snapshot(this.watchTables),
      selectedWatchTableId: this.selectedWatchTableId,
    });
  }

  /** Replace the editor snapshot without calling the backend (Undo/Redo). */
  restoreEditorSnapshot(text: string): boolean {
    let raw: unknown;
    try {
      raw = JSON.parse(text);
    } catch {
      return false;
    }
    if (!raw || typeof raw !== "object") return false;
    const data = raw as {
      programs?: unknown;
      mainProgramId?: string;
      activeProgramId?: string;
      watchTables?: unknown;
      selectedWatchTableId?: string | null;
    };
    if (!Array.isArray(data.programs)) return false;
    const units = normalizeProgramUnits(data.programs, data.mainProgramId);
    const scene = APART.map((key) => this.mainProgram.program.metadata?.[key] ?? "");
    this.programs = units.programs;
    this.mainProgramId = units.mainProgramId;
    if (scene.some(Boolean)) {
      const main = this.mainProgram.id;
      this.programs = this.programs.map((p) => (p.id === main ? { ...p, program: { ...p.program, metadata: withScene(p.program.metadata, scene, APART) } } : p));
    }
    if (data.activeProgramId && this.programs.some((p) => p.id === data.activeProgramId)) {
      this.activeProgramId = data.activeProgramId;
    } else {
      this.activeProgramId = defaultActiveProgramId(this.programs);
    }
    if (Array.isArray(data.watchTables)) {
      const tables = normalizeWatchTables(data.watchTables);
      if (tables.length) this.watchTables = tables;
      this.selectedWatchTableId =
        data.selectedWatchTableId && tables.some((t) => t.id === data.selectedWatchTableId)
          ? data.selectedWatchTableId
          : (tables[0]?.id ?? this.selectedWatchTableId);
    }
    this.selectedBranch = null;
    this.selectedParallel = null;
    const current = this.program;
    if (!current.rungs.some((r) => r.id === this.selectedRungId)) {
      this.selectedRungId = current.rungs[0]?.id ?? null;
    }
    this.acceptedContent = null;
    return true;
  }

  /** What a transfer to TIA Portal needs of the open project. */
  tiaProject(): TiaProject {
    return {
      id: this.activeProjectId ?? "",
      name: this.projectName,
      programs: withNumbers($state.snapshot(this.programs) as PlcProgramUnit[], this.symbols),
      tags: $state.snapshot(this.symbols) as PlcSymbol[],
      seeds: $state.snapshot(this.seeds) as Seed[],
    };
  }
}
