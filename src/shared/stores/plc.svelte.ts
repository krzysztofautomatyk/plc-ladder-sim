/**
 * Reactive PLC application store (Svelte 5 runes).
 */
import { api, listenFault, listenMemory, listenScanTick } from "../lib/api";
import {
  auditBannerNotice,
  auditExportText,
  auditProblemKeys,
  type AuditNotice,
} from "../lib/auditText";
import { createDemoProgram, uid } from "../lib/demoProgram";
import {
  createWaterTankProgram,
  createWaterTankSymbols,
  WATER_TANK_MEMORY_SEED,
} from "../lib/waterTankProgram";
import { downloadText } from "../lib/downloadText";
import { mergeTags } from "../lib/mergeTags";
import { SaveQueue } from "../lib/saveQueue";
import { formatAddress, parseVarString, setMembers, setNotation } from "../../features/ladder/lib/addressFormat";
import { tagNameLength } from "../../features/ladder/lib/elementFields";
import { withNumbers } from "../../features/siemens/blocks";
import { createWaterTankModbusMap } from "../lib/waterTankModbusMap";
import {
  createMainProgram,
  createUserProgram,
  defaultActiveProgramId,
  flattenProjectPrograms,
  migrateLegacyProgram,
  normalizeProgramUnits,
  programsContent,
  stableProjectId,
  validateProgramGraph,
} from "../lib/projectPrograms";
import { createStarterProjects } from "../lib/sampleProjects";
import {
  clampColumnWidth,
  createBlankProgram,
  createDefaultWatchTables,
  createWatchTable,
  DEFAULT_MEMORY_CONFIG,
  SIEMENS_MEMORY_CONFIG,
  defaultWatchColors,
  normalizeLayout,
  normalizeWatchColors,
  normalizeWatchTables,
  parseProjectFile,
  resolveWatchAddress,
  resizeWidths,
  watchTablesContent,
} from "../lib/watchTables";
import { createElement } from "../../features/ladder/elements";
import { withFreeInstanceNumber } from "../../features/ladder/lib/instanceNumbers";
import { parseTemplates, type LadderTemplate } from "../../features/ladder/lib/templates";
import {
  addToParallelBranch,
  insertBeforeCoils,
} from "../../features/ladder/lib/ladderEdit";
import {
  canMoveInRung,
  findInRung,
  moveInRung,
  type MoveDir,
} from "../../features/ladder/lib/ladderMove";
import { SvelteSet } from "svelte/reactivity";
import type {
  AuditReport,
  AuditStatus,
  Address,
  AppView,
  ForceRecord,
  MemArea,
  LadderElement,
  LadderProgram,
  LogEntry,
  MemoryConfig,
  MemorySnapshot,
  ModbusMapSnapshot,
  ModbusStatus,
  PlcProgramUnit,
  ProjectFile,
  ProjectLayout,
  ProjectParts,
  Seed,
  ThemeMode,
  WatchDock,
  WorkspaceFile,
  PaletteKind,
  PlcSymbol,
  ProgramInfo,
  Rung,
  ScanTickEvent,
  SimStatus,
  WatchAccess,
  WatchColor,
  WatchColorCondition,
  WatchColumns,
  WatchItem,
  WatchTable,
  WatchViewMode,
  WatchWriteMode,
  Controller,
  TiaProject,
} from "../lib/types";
import { unsaved, type UnsavedId } from "./unsaved.svelte";

function emptyMemory(): MemorySnapshot {
  // Match backend COMPACT_* sizes (R0…R255 for live MOVE/math/cmp on water-tank).
  return {
    coils: Array(256).fill(false),
    discrete_inputs: Array(256).fill(false),
    holding_registers: Array(256).fill(0),
    input_registers: Array(32).fill(0),
    memory_bits: Array(256).fill(false),
    memory_words: Array(256).fill(0),
    timer_et: Array(256).fill(0),
    timer_q: Array(256).fill(false),
    counter_cv: Array(256).fill(0),
    counter_q: Array(256).fill(false),
    run_state: "stop",
    scan_count: 0,
    last_scan_us: 0,
    cycle_ms: 20,
    program_hash: "",
    program_version: "",
    fault_code: 0,
    fault_message: "",
  };
}

/** The engine fields that command replies, scan events and memory images share. */
type EngineState = Pick<
  SimStatus,
  "run_state" | "scan_count" | "last_scan_us" | "cycle_ms" | "fault_code" | "fault_message"
>;

/** The scan runtime could not be built. Other fault codes come from a scan. */
const RUNTIME_FAULT_CODE = 100;

/** Section for signals that were added from the diagram. */
const WATCH_FROM_LADDER = "Z drabinki";

/** How often the process image is read while the engine does not run. */
const IDLE_REFRESH_MS = 500;

/** How often the state of the audit log file is asked for. */
const AUDIT_REFRESH_MS = 1000;
/** How often the window asks about the Modbus server. */
const MODBUS_REFRESH_MS = 1000;

/** One text for a fault, whether a command reply or an event reported it. */
function faultText(code: number, message: string): string {
  const next =
    code === RUNTIME_FAULT_CODE
      ? "press RUN again or restart the app."
      : "fix the cause and press RUN.";
  return `FAULT ${code}: ${message}. Outputs Q cleared: ${next}`;
}

function errorDetail(error: string | null | undefined): string {
  return error ? ` (${error})` : "";
}


function ensureOr(r: Rung): Rung {
  return { ...r, or_branches: r.or_branches ?? [] };
}

/** Replace the contents of a reactive set in place (keeps the same instance). */
function syncSet(target: SvelteSet<string>, values: string[]): void {
  target.clear();
  for (const v of values) target.add(v);
}

/** The plant around the simulated CPU and its visualization, in the metadata of the main program. */
export const SCENE = ["s7:plant", "s7:hmi"];

function withScene(metadata: Record<string, string> | undefined, texts: string[]): Record<string, string> {
  const rest = Object.fromEntries(Object.entries(metadata ?? {}).filter(([key]) => !SCENE.includes(key)));
  SCENE.forEach((key, i) => {
    if (texts[i]) rest[key] = texts[i];
  });
  return rest;
}

class PlcStore {
  /** Default project: dual-pump wet-well (not the small 4-rung demo). */
  private initialUnits = migrateLegacyProgram(
    createWaterTankProgram(),
    "Water_Tank_Dual_Pump",
  );
  programs = $state<PlcProgramUnit[]>(this.initialUnits.programs);
  mainProgramId = $state<string>(this.initialUnits.mainProgramId);
  activeProgramId = $state<string>(defaultActiveProgramId(this.initialUnits.programs));
  projectId = $state<string>(stableProjectId("Water_Tank_Dual_Pump", "seed"));
  projectName = $state<string>("Water_Tank_Dual_Pump");
  /** Workspace catalog: all projects, favorites and last-open project. */
  projects = $state<ProjectFile[]>([]);
  favorites = $state<string[]>([]);
  /** Networks saved for later use; they belong to the workspace, not to a project. */
  templates = $state.raw<LadderTemplate[]>([]);
  lastProjectId = $state<string | null>(null);
  activeProjectId = $state<string | null>(null);
  theme = $state<ThemeMode>("system");
  autoSaveEnabled = $state(true);
  /** Docked/floating/hidden Watch/Force panel (default docked, as in the IDE). */
  watchDock = $state<WatchDock>("docked");
  watchWidth = $state(360);
  watchFloating = $state({ x: 80, y: 80, width: 420, height: 640 });
  /** Increments when a whole project/program is loaded; clears Undo history. */
  historyEpoch = $state(0);
  memory = $state<MemorySnapshot>(emptyMemory());
  /** Active process-image forces (overrides scan/Modbus reads until released). */
  forces = $state<ForceRecord[]>([]);
  status = $state<SimStatus | null>(null);
  // Reactive sets: a single SvelteSet instance mutated in place keeps power-flow
  // highlighting reactive without relying on whole-object reassignment.
  activeElements = new SvelteSet<string>();
  activeRungs = new SvelteSet<string>();
  selectedRungId = $state<string | null>(null);
  /** One-shot request from Search usage to scroll to a network/element. */
  rungFocusRequest = $state<{ rungId: string; elementId: string | null; seq: number } | null>(null);
  private rungFocusSeq = 0;
  /** Insert target: which OR branch of the selected rung (null = main series). */
  selectedBranch = $state<number | null>(null);
  /** Insert target inside an inline parallel group (group id + branch index). */
  selectedParallel = $state<{ groupId: string; branch: number } | null>(null);
  message = $state<string>("");
  /** Why the engine refused the editor program, shown on the networks it names. */
  compileError = $state<{ text: string; rungIds: string[] } | null>(null);
  busy = $state(false);
  /** A project is being put in, part by part. */
  applying = $state(false);
  /** What the last proposal replaced. */
  projectBefore = $state.raw<ProjectParts | null>(null);
  cycleMs = $state(20);
  view = $state<AppView>("ladder");
  symbols = $state<PlcSymbol[]>([]);
  modbus = $state<ModbusStatus>({
    enabled: false,
    running: false,
    port: 5020,
    bind: "127.0.0.1",
    write_enabled: false,
    last_error: "",
  });
  modbusMap = $state<ModbusMapSnapshot>({
    entries: [],
    identity_fallback: true,
    write_protect_mode: "strict",
  });
  logs = $state<LogEntry[]>([]);
  /** The PLC that the open project is written for. */
  controller = $state<Controller>("plc_sim");
  memoryConfig = $state<MemoryConfig>({
    inputs: 128,
    outputs: 128,
    markers: 1024,
    data16: 1024,
    data32: 0,
    internal16: 1024,
    timers: 64,
    counters: 64,
  });
  memoryLimits = $state<MemoryConfig>({
    inputs: 4096,
    outputs: 4096,
    markers: 4096,
    data16: 4096,
    data32: 2048,
    internal16: 4096,
    timers: 256,
    counters: 256,
  });
  registerPool = $state(4096);

  /** Element property dialog target */
  editingElement = $state<LadderElement | null>(null);
  editingRungId = $state<string | null>(null);
  /** Explicit flag — more reliable for Svelte 5 class reactivity */
  dialogOpen = $state(false);

  private unsubs: Array<() => void> = [];
  /** Fault that a scan event reported since `start()` sent its command. */
  private faultSeen: EngineState | null = null;
  private refreshInFlight = false;
  /** The request for the audit state in flight; there is at most one. */
  private auditRequest: Promise<void> | null = null;
  /** State of the audit log file; `null` until the backend has answered. */
  auditStatus = $state<AuditStatus | null>(null);
  /** The last request failed, so `auditStatus` may be out of date. */
  auditUnknown = $state(false);
  /** Kinds of audit problems hidden with Hide; kept in memory only. */
  private hiddenAudit = new SvelteSet<string>();
  /** Content as last loaded or exported; `$state`, because Export changes it alone. */
  private savedContent = $state(programsContent(this.programs));
  /** Content that the backend last accepted, `null` when unknown. */
  private acceptedContent: string | null = null;
  /** Logic of all programs at the last load, `null` when unknown. */
  private loadedLogic = $state.raw<string | null>(null);

  /** Watch / Force tables live at project level (Project tree → Watch / Force). */
  watchTables = $state<WatchTable[]>(createDefaultWatchTables([]));
  selectedWatchTableId = $state<string | null>(null);
  private watchSavedContent = $state("");
  /** Tables were generated from the loaded program, not edited by the user yet. */
  private watchAutoGenerated = true;
  /** Split centre: program/PLC pane left, Watch/Force table right. */
  splitView = $state(false);
  splitRatio = $state(0.55);
  /** Edit shows every control; work hides configuration and leaves live values. */
  watchMode = $state<WatchViewMode>("edit");
  private savedSplitView = $state(false);
  private savedSplitRatio = $state(0.55);
  private savedWatchMode = $state<WatchViewMode>("edit");
  private savedWatchDock = $state<WatchDock>("docked");
  private savedWatchWidth = $state(360);
  private savedWatchFloating = $state({ x: 80, y: 80, width: 420, height: 640 });

  /** Initial memory values saved with the project and written after reset. */
  seeds = $state<Seed[]>([]);
  savedProjectAt = $state("");
  savedProjectPath = $state("");
  private projectNameAtSave = $state("");

  constructor() {
    this.watchSavedContent = watchTablesContent(this.watchTables);
    this.selectedWatchTableId = this.watchTables[0]?.id ?? null;
    this.activeProjectId = this.projectId;
    this.lastProjectId = this.projectId;
  }

  /** Currently edited program unit (Main or a user program). */
  get activeProgram(): PlcProgramUnit {
    return (
      this.programs.find((p) => p.id === this.activeProgramId) ??
      this.programs.find((p) => p.kind === "program") ??
      this.programs[0]!
    );
  }

  /** The active program's ladder — the existing editor/store API operates here. */
  get program(): LadderProgram {
    return this.activeProgram.program;
  }

  set program(value: LadderProgram) {
    const unit = this.programs.find((p) => p.id === this.activeProgramId) ?? this.programs[0];
    if (!unit) return;
    const next = normalizeProgram(value);
    unit.program = next;
    if (unit.kind === "program") {
      unit.name = next.name || unit.name;
      unit.description = next.description;
    }
  }

  get mainProgram(): PlcProgramUnit {
    return (
      this.programs.find((p) => p.kind === "main") ??
      this.programs.find((p) => p.id === this.mainProgramId) ??
      this.programs[0]!
    );
  }

  /** Validation errors of the Main call graph, updated reactively with edits. */
  get programGraphErrors(): string[] {
    return validateProgramGraph(this.programs, this.mainProgramId, this.controller === "siemens").errors;
  }

  get isMultiProgram(): boolean {
    return (
      this.programs.filter((p) => p.kind === "program").length > 1 ||
      this.mainProgram.calls.length !== 1
    );
  }

  private syncProgramLadders() {
    for (const unit of this.programs) {
      unit.program.name = unit.name;
      unit.program.description = unit.description;
    }
  }

  async init() {
    const st = await api.getStatus();
    if (st.ok && st.data) {
      this.status = st.data;
      this.cycleMs = st.data.cycle_ms;
    }

    // Bring back the whole workspace (all projects, favorites, last project)
    // or the legacy single saved project; on a fresh install load the
    // dual-pump wet-well so the canvas is never left on the tiny demo.
    const restored = (await this.tryRestoreWorkspace()) || (await this.tryRestoreSavedProject());
    if (!restored) {
      await this.installWaterTank();
      await this.seedWorkspaceCatalog();
    } else if (this.projects.length === 0) {
      this.ensureCatalogHasCurrent();
    }

    const mem = await api.getMemory(true);
    if (mem.ok && mem.data) this.memory = mem.data;

    await this.refreshSymbols();
    await this.refreshModbus();
    await this.refreshMemoryConfig();
    await this.refreshForces();

    this.unsubs.push(
      await listenScanTick((payload) => {
        this.applyScanEvent(payload as ScanTickEvent);
      })
    );
    this.unsubs.push(
      await listenMemory((payload) => {
        const image = payload as MemorySnapshot;
        if (!this.isLateRunEvent(image)) this.memory = image;
      })
    );
    this.unsubs.push(
      await listenFault((payload) => {
        const t = payload as ScanTickEvent;
        this.applyScanEvent(t);
        this.message = faultText(t.fault_code, t.fault_message);
      })
    );

    // No scan events arrive outside RUN, but a Modbus client can still write.
    const refresh = setInterval(() => void this.refreshIdleMemory(), IDLE_REFRESH_MS);
    this.unsubs.push(() => clearInterval(refresh));
  }

  /**
   * Asks about the audit log now and every second, in every engine state: a
   * failed write makes no event, and the check at start-up ends before the
   * window exists. Not part of `init()`, which the shell does not wait for.
   */
  watchAudit() {
    this.pollAuditStatus();
    const timer = setInterval(() => this.pollAuditStatus(), AUDIT_REFRESH_MS);
    this.unsubs.push(() => clearInterval(timer));
  }

  /** Skips its turn while a request is in flight. */
  private pollAuditStatus() {
    if (!this.auditRequest) void this.askAuditStatus();
  }

  /**
   * Brings a state asked for after this call: a request already in flight may
   * have been answered before what the caller has just done.
   */
  async refreshAudit() {
    while (this.auditRequest) await this.auditRequest;
    await this.askAuditStatus();
  }

  /** Silent: a failed request keeps the last answer and writes no `message`. */
  private askAuditStatus(): Promise<void> {
    const request = api
      .getAuditStatus()
      .then((res) => {
        if (res.ok && res.data) this.auditStatus = res.data;
        this.auditUnknown = !(res.ok && res.data);
      })
      .finally(() => {
        this.auditRequest = null;
      });
    this.auditRequest = request;
    return request;
  }

  /**
   * Asks about the Modbus server every second: it makes no event when it cannot
   * accept connections. Like `watchAudit()`, not part of `init()`.
   */
  watchModbus() {
    let asking = false;
    const timer = setInterval(async () => {
      if (asking) return;
      asking = true;
      await this.askModbusStatus();
      asking = false;
    }, MODBUS_REFRESH_MS);
    this.unsubs.push(() => clearInterval(timer));
  }

  /** Silent, except that a problem of the server and its end get a message. */
  private async askModbusStatus() {
    const before = this.modbus;
    const res = await api.getModbusStatus();
    // A command that finished meanwhile knows better than this answer.
    if (!res.ok || !res.data || this.modbus !== before) return;
    const problem = res.data.last_error;
    if (problem && problem !== before.last_error) {
      this.message = `Modbus: ${problem}`;
    } else if (!problem && this.message === `Modbus: ${before.last_error}`) {
      this.message = "Modbus: accepting connections again";
    }
    this.modbus = res.data;
  }

  /** Exports the report; the message comes from a state asked for afterwards. */
  async exportAudit(): Promise<{ report?: AuditReport; message: string }> {
    const res = await api.exportAudit();
    if (!res.ok || !res.data) return { message: auditExportText(res, null) };
    await this.refreshAudit();
    const status = this.auditUnknown ? null : this.auditStatus;
    return { report: res.data, message: auditExportText(res, status) };
  }

  destroy() {
    for (const u of this.unsubs) u();
    this.unsubs = [];
  }

  private inRun(): boolean {
    return this.status?.run_state === "run";
  }

  /** `running` follows `run_state`: a stopped or faulted engine never reads as running. */
  private applyEngineState(s: EngineState) {
    if (!this.status) return;
    this.status = {
      ...this.status,
      running: s.run_state === "run",
      run_state: s.run_state,
      scan_count: s.scan_count,
      last_scan_us: s.last_scan_us,
      cycle_ms: s.cycle_ms,
      fault_code: s.fault_code,
      fault_message: s.fault_message,
    };
  }

  /**
   * A `run` event can arrive after the STOP or FAULT that ended its run. The
   * engine raises `scan_count` after every good scan and RUN does not clear it,
   * so only a larger count belongs to a new run, whoever started it.
   */
  private isLateRunEvent(s: EngineState): boolean {
    const shown = this.status;
    return (
      !!shown &&
      shown.run_state !== "run" &&
      s.run_state === "run" &&
      s.scan_count <= shown.scan_count
    );
  }

  private applyScanEvent(t: ScanTickEvent) {
    if (t.run_state === "fault") this.faultSeen = t;
    if (this.isLateRunEvent(t)) return;
    syncSet(this.activeElements, t.active_elements ?? []);
    syncSet(this.activeRungs, t.active_rungs ?? []);
    this.applyEngineState(t);
  }

  /**
   * Silent: it never writes `message`. A reply is used only if nothing replaced
   * the image or the status since the request, because that data is newer.
   */
  private async refreshIdleMemory() {
    if (this.inRun() || this.refreshInFlight) return;
    const { memory, status } = this;
    this.refreshInFlight = true;
    try {
      const res = await api.getMemory(true);
      if (!res.ok || !res.data || this.inRun()) return;
      if (this.memory !== memory || this.status !== status) return;
      this.memory = res.data;
      // A `run` image here is a new run: the request left after STOP or FAULT.
      this.applyEngineState(res.data);
    } finally {
      this.refreshInFlight = false;
    }
  }

  /** A refused load leaves the engine on its program, which in RUN keeps scanning. */
  private loadErrorText(error: string | null | undefined): string {
    if (this.inRun()) {
      return error
        ? `${error}. Not loaded, previous program still running: fix it and apply again.`
        : "Program not loaded, previous program still running. Apply again or restart the app.";
    }
    return error
      ? `${error}. Not loaded: fix the program and press RUN.`
      : "Program not loaded. Press RUN again or restart the app.";
  }

  /** Every load goes through here, or the footer keeps the previous program's hash. */
  private applyProgramInfo(info: ProgramInfo | null | undefined) {
    this.compileError = null;
    this.loadedLogic = null;
    if (!info || !this.status) return;
    this.status = { ...this.status, program_hash: info.hash, program_version: info.version };
  }

  /** The compiler names networks by their position in the program it was given. */
  private markCompileError(
    sent: LadderProgram,
    error: string,
    text: string,
    rungSource?: Array<{ programId: string; rungId: string }>,
  ) {
    const rungIds = [...error.matchAll(/\bnetwork (\d+)\b/g)]
      .map((m) => rungSource?.[Number(m[1])]?.rungId ?? sent.rungs[Number(m[1])]?.id)
      .filter((id): id is string => !!id);
    this.compileError = { text, rungIds };
  }

  /** An edit is unsaved until it is exported: RUN and "load" do not keep the program. */
  get programDirty(): boolean {
    return programsContent(this.programs) !== this.savedContent;
  }

  /** The editor has logic that the PLC did not get. */
  get logicBehind(): boolean {
    return this.loadedLogic !== null && programsLogic(this.programs) !== this.loadedLogic;
  }

  /** A single program that arrived from outside the editor: Main → that program. */
  private showLoadedProgram(program: LadderProgram) {
    const source = normalizeProgram(program);
    const migrated = migrateLegacyProgram(source, source.name);
    // A network of the previous program would take the next instruction unseen.
    if (!source.rungs.some((r) => r.id === this.selectedRungId)) {
      this.selectedRungId = null;
    }
    // The network may have kept its id and lost the branch.
    this.selectedBranch = null;
    this.selectedParallel = null;
    this.programs = migrated.programs;
    this.mainProgramId = migrated.mainProgramId;
    this.activeProgramId = defaultActiveProgramId(this.programs);
    this.projectName = source.name;
    this.savedContent = programsContent(this.programs);
    this.acceptedContent = programContent(this.program);
    this.historyEpoch += 1;
  }

  async pushProgram() {
    this.busy = true;
    // Snapshot before awaiting: an edit made meanwhile is not part of the load.
    const units = $state.snapshot(this.programs) as PlcProgramUnit[];
    const mainId = this.mainProgramId;
    const activeContent = programContent(this.program);
    const flattened = flattenProjectPrograms(units, this.projectName, mainId, this.controller === "siemens");
    if (!flattened.program) {
      this.busy = false;
      const error = flattened.errors.join("; ") || "invalid program graph";
      const text = this.loadErrorText(error);
      this.compileError = { text, rungIds: [] };
      this.message = text;
      return { ok: false, error };
    }
    const sent = normalizeProgram(flattened.program);
    const res = await api.updateProgram(sent);
    this.busy = false;
    if (res.ok) {
      this.acceptedContent = this.isMultiProgram ? null : activeContent;
    }
    if (res.ok && res.data) {
      this.message = `Program loaded · ${res.data.instruction_count} instr · ${res.data.hash.slice(0, 12)}…`;
      this.applyProgramInfo(res.data);
      this.loadedLogic = programsLogic(units);
    } else if (!res.ok) {
      this.message = this.loadErrorText(res.error);
      this.markCompileError(sent, res.error ?? "", this.message, flattened.rungSource);
    }
    return res;
  }

  /** The editor must never show a program that the backend refused. */
  private async replaceProgram(candidate: LadderProgram) {
    const next = normalizeProgram(candidate);
    this.busy = true;
    const res = await api.updateProgram(next);
    this.busy = false;
    if (res.ok) {
      this.showLoadedProgram(next);
      this.applyProgramInfo(res.data);
    }
    return res;
  }

  async start() {
    const pushed = await this.pushProgram();
    // The engine still holds the previous program, which the editor no longer shows.
    if (!pushed.ok) return;

    this.faultSeen = null;
    const res = await api.start();
    if (!res.ok || !res.data) {
      this.message = `Simulation not started. Press RUN again or restart the app.${errorDetail(res.error)}`;
      return;
    }
    this.status = res.data;
    // The first scan can fault before the reply arrives, and the reply may still say `run`.
    const fault: EngineState | null =
      this.faultSeen ?? (res.data.run_state === "fault" ? res.data : null);
    if (fault) {
      this.applyEngineState(fault);
      this.message = faultText(fault.fault_code, fault.fault_message);
    } else {
      this.message = "Simulation RUN";
    }
  }

  async stop() {
    const res = await api.stop();
    if (res.ok && res.data) {
      this.status = res.data;
      this.applyEngineState(res.data);
      this.activeElements.clear();
      this.activeRungs.clear();
      this.message =
        res.data.run_state === "fault"
          ? faultText(res.data.fault_code, res.data.fault_message)
          : "Simulation STOP";
    } else {
      this.message = `Simulation not stopped. Press STOP again or close the app.${errorDetail(res.error)}`;
    }
  }

  async setCycle(ms: number) {
    const previous = this.cycleMs;
    this.cycleMs = ms;
    const res = await api.setCycleMs(ms);
    if (!res.ok) {
      this.cycleMs = previous;
      this.message = `Cycle time not changed, still ${previous} ms.${errorDetail(res.error)}`;
    } else if (res.data != null) this.cycleMs = res.data;
  }

  async toggleDiscrete(addr: number) {
    await this.setDiscreteValue(addr, !(this.memory.discrete_inputs[addr] ?? false));
  }

  async setDiscreteValue(addr: number, value: boolean) {
    const res = await api.setDiscrete(addr, value);
    if (res.ok) {
      const next = [...this.memory.discrete_inputs];
      while (next.length <= addr) next.push(false);
      next[addr] = value;
      this.memory = { ...this.memory, discrete_inputs: next };
    }
  }

  async setHolding(addr: number, value: number) {
    const res = await api.setHolding(addr, value);
    if (res.ok) {
      const next = [...this.memory.holding_registers];
      while (next.length <= addr) next.push(0);
      next[addr] = value;
      this.memory = { ...this.memory, holding_registers: next };
    }
  }

  async toggleMemoryBit(addr: number) {
    await this.setMemoryBitValue(addr, !(this.memory.memory_bits[addr] ?? false));
  }

  async setMemoryBitValue(addr: number, value: boolean) {
    const res = await api.setMemoryBit(addr, value);
    if (res.ok) {
      const next = [...this.memory.memory_bits];
      while (next.length <= addr) next.push(false);
      next[addr] = value;
      this.memory = { ...this.memory, memory_bits: next };
    }
  }

  /** Force an output by hand. Not in RUN, where the program owns Q. */
  async toggleCoil(addr: number) {
    if (this.status?.run_state === "run") return;
    await this.setCoilValue(addr, !(this.memory.coils[addr] ?? false));
  }

  async setCoilValue(addr: number, value: boolean) {
    if (this.status?.run_state === "run") return;
    const res = await api.setCoil(addr, value);
    if (res.ok) {
      const next = [...this.memory.coils];
      while (next.length <= addr) next.push(false);
      next[addr] = value;
      this.memory = { ...this.memory, coils: next };
    } else {
      this.message = `Q${addr} not changed. Click the bit again or restart the app.${errorDetail(res.error)}`;
    }
  }

  async setMemoryWord(addr: number, value: number) {
    const res = await api.setMemoryWord(addr, value);
    if (res.ok) {
      const next = [...this.memory.memory_words];
      while (next.length <= addr) next.push(0);
      next[addr] = value;
      this.memory = { ...this.memory, memory_words: next };
    }
  }

  // ── Process-image forces (Simulation mode) ────────────────────────────────

  async refreshForces(): Promise<void> {
    if (typeof api.getForces !== "function") return;
    const res = await api.getForces();
    if (res.ok && Array.isArray(res.data)) this.forces = res.data;
  }

  private async refreshMemoryAfterForce(): Promise<void> {
    if (typeof api.getMemory !== "function") return;
    const res = await api.getMemory(true);
    if (res.ok && res.data) this.memory = res.data;
  }

  async setForce(
    area: MemArea,
    index: number,
    value: number,
    bit: number | null = null,
  ): Promise<boolean> {
    if (typeof api.setForceValue !== "function") return false;
    const res = await api.setForceValue(area, index, bit, value);
    if (!res.ok) {
      this.message = `Wymuszenie nieudane: ${res.error ?? "błąd"}`;
      return false;
    }
    const rec = res.data ?? { area, index, bit, value };
    this.forces = [
      ...this.forces.filter(
        (f) =>
          !(
            f.area === rec.area &&
            f.index === rec.index &&
            (f.bit ?? null) === (rec.bit ?? null)
          ),
      ),
      rec,
    ];
    await this.refreshMemoryAfterForce();
    this.message = `Wymuszono ${formatAddress({ area, index, bit: bit ?? undefined })} = ${value}`;
    return true;
  }

  async releaseForce(area: MemArea, index: number, bit: number | null = null): Promise<boolean> {
    if (typeof api.releaseForceValue !== "function") return false;
    const res = await api.releaseForceValue(area, index, bit);
    if (!res.ok) {
      this.message = `Nie udało się zwolnić wymuszenia: ${res.error ?? "błąd"}`;
      return false;
    }
    this.forces = this.forces.filter(
      (f) => !(f.area === area && f.index === index && (f.bit ?? null) === bit),
    );
    await this.refreshMemoryAfterForce();
    this.message = `Zwolniono wymuszenie ${formatAddress({ area, index, bit: bit ?? undefined })}`;
    return true;
  }

  async releaseAllForces(): Promise<number> {
    if (typeof api.releaseAllForces !== "function") return 0;
    const res = await api.releaseAllForces();
    if (!res.ok) {
      this.message = `Nie udało się zwolnić wymuszeń: ${res.error ?? "błąd"}`;
      return 0;
    }
    const removed = res.data ?? this.forces.length;
    this.forces = [];
    await this.refreshMemoryAfterForce();
    this.message = removed > 0 ? `Zwolniono wymuszenia (${removed})` : "Brak aktywnych wymuszeń";
    return removed;
  }

  setView(v: AppView) {
    this.view = v;
  }

  // ── PLC programs (Main + real user programs) ──────────────────────────────

  selectProgram(id: string) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    this.activeProgramId = id;
    this.view = "ladder";
    this.rungFocusRequest = null;
    const rungs = unit.program.rungs;
    const keep = this.selectedRungId && rungs.some((r) => r.id === this.selectedRungId);
    if (!keep) this.selectedRungId = rungs[0]?.id ?? null;
    this.selectedBranch = null;
    this.selectedParallel = null;
  }

  private uniqueProgramName(base: string, excludeId?: string): string {
    const names = new Set(
      this.programs.filter((p) => p.id !== excludeId).map((p) => p.name.toLowerCase()),
    );
    let name = base;
    let n = 2;
    while (names.has(name.toLowerCase())) {
      name = `${base}_${n}`;
      n += 1;
    }
    return name;
  }

  addProgram(name?: string): string {
    const clean = this.uniqueProgramName((name ?? `Program_${this.programs.length}`).trim() || "Program");
    const unit = createUserProgram(clean);
    this.programs = [...this.programs, unit];
    const main = this.mainProgram;
    main.calls = [...main.calls, unit.id];
    this.selectProgram(unit.id);
    this.message = `Program added: ${clean}`;
    return unit.id;
  }

  removeProgram(id: string): boolean {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit || unit.kind === "main" || id === this.mainProgramId) {
      this.message = "Main is the mandatory entry point and cannot be removed";
      return false;
    }
    if (this.programs.filter((p) => p.kind === "program").length <= 1) {
      this.message = "A project needs at least one user program";
      return false;
    }
    this.programs = this.programs
      .filter((p) => p.id !== id)
      .map((p) => ({ ...p, calls: p.calls.filter((c) => c !== id) }));
    if (this.activeProgramId === id) {
      const next = this.programs.find((p) => p.kind === "program") ?? this.mainProgram;
      this.activeProgramId = next.id;
      this.selectedRungId = next.program.rungs[0]?.id ?? null;
      this.selectedBranch = null;
      this.selectedParallel = null;
    }
    this.message = `Program removed: ${unit.name}`;
    return true;
  }

  renameProgram(id: string, name: string): boolean {
    const unit = this.programs.find((p) => p.id === id);
    const clean = name.trim().slice(0, 60);
    if (!unit) return false;
    if (unit.kind === "main") return false;
    if (!clean) return false;
    const other = this.programs.find(
      (p) => p.id !== id && p.name.toLowerCase() === clean.toLowerCase(),
    );
    if (other) {
      this.message = `Program name already used: ${clean}`;
      return false;
    }
    unit.name = clean;
    unit.program.name = clean;
    this.message = `Renamed program to ${clean}`;
    return true;
  }

  setProgramCalls(id: string, calls: string[]) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    unit.calls = [...calls];
  }

  addProgramCall(id: string, targetId: string) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    unit.calls = [...unit.calls, targetId];
  }

  removeProgramCall(id: string, targetId: string) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    unit.calls = unit.calls.filter((c) => c !== targetId);
  }

  moveProgramCall(id: string, targetId: string, dir: -1 | 1) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    const index = unit.calls.indexOf(targetId);
    const to = index + dir;
    if (index < 0 || to < 0 || to >= unit.calls.length) return;
    const calls = [...unit.calls];
    [calls[index], calls[to]] = [calls[to]!, calls[index]!];
    unit.calls = calls;
  }

  /** Update a program's name/description/version metadata without touching rungs. */
  updateProgramMeta(id: string, patch: Partial<Pick<PlcProgramUnit, "name" | "description">> & { version?: string }) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    if (patch.name != null && unit.kind !== "main") this.renameProgram(id, patch.name);
    if (patch.description != null) {
      unit.description = patch.description;
      unit.program.description = patch.description;
    }
    if (patch.version != null && patch.version.trim()) unit.program.version = patch.version.trim();
  }

  private takeSymbols(symbols: PlcSymbol[]) {
    setMembers(symbols);
    this.symbols = symbols;
  }

  async refreshSymbols() {
    const res = await api.getSymbols();
    if (res.ok && res.data) this.takeSymbols(res.data.symbols);
  }

  async saveSymbols(symbols: PlcSymbol[]): Promise<string | null> {
    const res = await api.setSymbols(symbols);
    if (res.ok && res.data) {
      this.takeSymbols(res.data.symbols);
      this.message = `PLC tags saved (${this.symbols.length})`;
      return null;
    }
    this.message = res.error ?? "save symbols failed";
    return res.error ?? "save symbols failed";
  }

  async refreshModbus() {
    const [st, map] = await Promise.all([api.getModbusStatus(), api.getModbusMap()]);
    if (st.ok && st.data) this.modbus = st.data;
    if (map.ok && map.data) this.modbusMap = map.data;
  }

  async refreshLogs(limit = 500, level = "trace") {
    const res = await api.getLogs(limit, level);
    if (res.ok && res.data) this.logs = res.data;
  }

  async clearLogs() {
    const res = await api.clearLogs();
    if (res.ok) this.logs = [];
  }

  async refreshMemoryConfig() {
    const res = await api.getMemoryConfig();
    if (res.ok && res.data) {
      this.memoryConfig = res.data.config;
      this.memoryLimits = res.data.limits;
      this.registerPool = res.data.register_pool;
    }
  }

  async saveMemoryConfig(config: MemoryConfig): Promise<string | null> {
    const res = await api.setMemoryConfig(config);
    if (res.ok && res.data) {
      this.memoryConfig = res.data.config;
      this.memoryLimits = res.data.limits;
      this.registerPool = res.data.register_pool;
      this.message = "Memory allocation saved";
      return null;
    }
    this.message = res.error ?? "save memory allocation failed";
    return res.error ?? "save failed";
  }

  async startModbus(): Promise<string | null> {
    const res = await api.startModbus();
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = `Modbus ON · port ${res.data.port}`;
      return null;
    }
    const error = res.error ?? "Modbus start failed";
    this.message = error;
    await this.refreshModbus();
    return error;
  }

  async stopModbus() {
    const res = await api.stopModbus();
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = "Modbus OFF";
    }
  }

  async setModbusPort(port: number) {
    const res = await api.setModbusPort(port);
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = `Modbus port → ${port}`;
    } else {
      this.message = res.error ?? "set port failed";
      await this.refreshModbus();
    }
  }

  async setModbusWriteEnabled(allow: boolean): Promise<string | null> {
    const res = await api.setModbusWriteEnabled(allow);
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = allow ? "Modbus writes enabled" : "Modbus read-only";
      return null;
    }
    const error = res.error ?? "set Modbus write mode failed";
    this.message = error;
    await this.refreshModbus();
    return error;
  }

  async saveModbusMap(map: ModbusMapSnapshot): Promise<string | null> {
    const res = await api.setModbusMap(map);
    if (res.ok && res.data) {
      this.modbusMap = res.data;
      this.message = `Modbus map saved (${res.data.entries.length} entries)`;
      return null;
    }
    this.message = res.error ?? "save map failed";
    return res.error ?? "save map failed";
  }

  /** Server and write gate as read from the backend, for status messages. */
  private modbusStateText(st: ModbusStatus): string {
    return `MB ${st.running ? "ON" : "OFF"} :${st.port} · writes ${st.write_enabled ? "ON" : "OFF"}`;
  }

  /**
   * The user's explicit "apply map and allow writes". A map that cannot be saved
   * must not open the write gate or start the server on the previous map.
   */
  async applyWaterTankMap() {
    if (!(await unsaved.confirmDiscard(["modbusMap"]))) return;
    const mapErr = await this.saveModbusMap(createWaterTankModbusMap());
    if (mapErr) {
      this.message = `Błąd mapy Modbus (zapis i serwer bez zmian): ${mapErr}`;
      return;
    }
    unsaved.reload("modbusMap");
    const writeErr = await this.setModbusWriteEnabled(true);
    const startErr = this.modbus.running ? null : await this.startModbus();

    const st = await api.getModbusStatus();
    let state = `Modbus status unavailable: ${st.error ?? "get_modbus_status failed"}`;
    if (st.ok && st.data) {
      this.modbus = st.data;
      state = this.modbusStateText(st.data);
    }
    this.message = ["Mapa HR100–150", state, writeErr, startErr].filter(Boolean).join(" · ");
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
      this.message = "Demo program loaded";
      await this.refreshProgramFromBackend();
    } else {
      const retry = await this.replaceProgram(createDemoProgram());
      this.message = retry.ok
        ? "Demo program loaded"
        : `Demo load failed: ${retry.error ?? res.error ?? "update_program failed"}`;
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
    await this.installWaterTank();
  }

  /** The load itself, without a question. */
  private async installWaterTank() {
    this.busy = true;
    this.view = "ladder";
    this.message = "Loading Water_Tank_Dual_Pump…";
    try {
      if (this.status?.running || this.status?.run_state === "run") {
        await this.stop();
      }
      // Fresh object so Svelte 5 always re-renders the canvas (38 networks).
      const prog = normalizeProgram(createWaterTankProgram());
      const res = await api.updateProgram(prog);
      if (!res.ok) {
        this.message = `Water tank COMPILE ERROR: ${res.error ?? "update_program failed"}`;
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
        tagError = `PLC tags not replaced: ${symRes.error ?? "set_symbols failed"}`;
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
          mapOutcome = "Modbus map kept (writes ON) → Mapa rejestrów";
        } else {
          mapErr = await this.saveModbusMap(createWaterTankModbusMap());
          if (!mapErr) unsaved.reload("modbusMap");
          mapOutcome = "Modbus map replaced: HR100–150";
        }
      } else {
        mapOutcome = `Modbus map kept · Modbus status unavailable: ${st.error ?? "get_modbus_status failed"}`;
      }
      const outcome = mapErr
        ? `Water tank loaded · Modbus map error: ${mapErr}`
        : [mapOutcome, prog.name, `${prog.rungs.length} nets`, mbState, "200/700/800 cm"]
            .filter(Boolean)
            .join(" · ");
      this.message = tagError ? `${tagError} · ${outcome}` : outcome;
    } catch (e) {
      this.message = `Water tank load failed: ${e instanceof Error ? e.message : String(e)}`;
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
      program: this.program,
      tags: this.symbols,
      seeds: [],
      map: this.modbusMap,
    };
    // Not `busy`, which the steps below set and clear for themselves.
    this.applying = true;
    try {
      if (parts.program) {
        const isRunning = () => this.status?.running || this.status?.run_state === "run";
        if (isRunning()) await this.stop();
        if (isRunning()) return ["Symulacja nie zatrzymała się, więc nic nie zmieniono."];
        const program = normalizeProgram($state.snapshot(parts.program) as LadderProgram);
        const res = await this.replaceProgram(program);
        // Tags and values belong to the program, so nothing else is changed.
        if (!res.ok) return [`Program: ${res.error ?? "update_program failed"}`];
        this.selectedRungId = program.rungs[0]?.id ?? null;
        this.projectBefore = before;
        if (clearMemory) {
          const cleared = await api.resetMemory();
          if (!cleared.ok) errors.push(`Pamięć: ${cleared.error ?? "reset failed"}`);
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
        if (error) errors.push(`Tagi: ${error}`);
        else unsaved.reload("tags");
      }
      if (parts.map) {
        const error = await this.saveModbusMap($state.snapshot(parts.map) as ModbusMapSnapshot);
        if (error) errors.push(`Mapa Modbus: ${error}`);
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
    this.message = errors.length === 0 ? "Przywrócono poprzedni projekt" : errors.join(" · ");
  }

  /** Writes values into the memory; gives what went wrong. */
  async putValues(values: Seed[]): Promise<string[]> {
    const errors: string[] = [];
    for (const value of values) {
      const error = await this.setSeed(value);
      if (error) errors.push(`${formatAddress(value)}: ${error}`);
    }
    return errors;
  }

  private async setSeed({ area, index, value }: Seed): Promise<string | null> {
    const res = await (() => {
      switch (area) {
        case "discrete":
          return api.setDiscrete(index, value !== 0);
        case "memory_bit":
          return api.setMemoryBit(index, value !== 0);
        case "holding":
          return api.setHolding(index, value);
        case "memory_word":
          return api.setMemoryWord(index, value);
        default:
          return Promise.resolve({ ok: false, error: "cannot start with a value" });
      }
    })();
    return res.ok ? null : (res.error ?? "not set");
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

  async refreshProgramFromBackend() {
    const prog = await api.getProgram();
    if (prog.ok && prog.data) this.showLoadedProgram(normalizeProgram(prog.data));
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
      this.message = fromBackend ? "Exported program JSON" : "Exported program JSON (client)";
    } else {
      // A file that Import would refuse is no way back to this program.
      const check = await api.checkProgram(normalizeProgram(this.program));
      if (!(await downloadText(filename, editorText))) return this.notExported();
      if (!check.ok) {
        this.message = `Exported editor program · Import refuses this file until the program is fixed${errorDetail(check.error)}`;
        return;
      }
      this.message = "Exported editor program · not loaded into the PLC";
    }
    this.savedContent = unitsAtStart;
  }

  /** The program stays unsaved, so that closing the app still asks about it. */
  private notExported() {
    this.message = "Program not exported: the file could not be saved";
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
      this.message = "Imported program";
    } else {
      let parsed: LadderProgram;
      try {
        parsed = normalizeProgram(JSON.parse(text) as LadderProgram);
      } catch {
        this.message = `Program not imported. Choose a valid program JSON file.${errorDetail(res.error)}`;
        return;
      }
      const retry = await this.replaceProgram(parsed);
      this.message = retry.ok
        ? "Imported program (client parse)"
        : `Import failed: ${retry.error ?? res.error ?? "update_program failed"}`;
    }
  }

  async exportBytecode() {
    const res = await api.exportBytecode();
    if (res.ok && res.data) {
      const saved = await downloadText(`${this.program.name}.bc.hex`, res.data);
      this.message = saved ? "Exported bytecode (hex)" : "Bytecode not exported";
    } else {
      this.message = res.error ?? "bytecode export failed";
    }
  }

  async resetMemory() {
    const res = await api.resetMemory();
    if (res.ok && res.data) {
      this.memory = res.data;
      this.forces = [];
      // Reset also clears the fault and the scan counter that `isLateRunEvent` reads.
      this.applyEngineState(res.data);
      this.message = "Process image reset";
    } else {
      this.message = res.error ?? "reset failed";
    }
  }

  addRung() {
    const r: Rung = {
      id: uid("rung"),
      comment: "New rung",
      enabled: true,
      or_branches: [],
      elements: [
        {
          type: "contact_no",
          id: uid("c"),
          address: { area: "discrete", index: 0 },
        },
        {
          type: "coil",
          id: uid("q"),
          address: { area: "coil", index: 0 },
        },
      ],
    };
    this.program = {
      ...this.program,
      rungs: [...this.program.rungs, r],
    };
    this.selectedRungId = r.id;
  }

  removeRung(id: string) {
    this.program = {
      ...this.program,
      rungs: this.program.rungs.filter((r) => r.id !== id),
    };
    if (this.selectedRungId === id) {
      this.selectedRungId = null;
      this.selectedBranch = null;
      this.selectedParallel = null;
    }
  }

  addElement(rungId: string, kind: PaletteKind) {
    if (kind === "or_branch") {
      this.addOrBranch(rungId);
      return;
    }
    const el = withFreeInstanceNumber(createElement(kind), this.program);
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        return { ...rr, elements: insertBeforeCoils(rr.elements, el) };
      }),
    };
  }

  addOrBranch(rungId: string) {
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        return {
          ...rr,
          or_branches: [
            ...rr.or_branches,
            [
              {
                type: "contact_no",
                id: uid("or"),
                address: { area: "discrete", index: 0 },
              },
            ],
          ],
        };
      }),
    };
  }

  addToOrBranch(rungId: string, branchIdx: number, kind: PaletteKind) {
    // Coils and OR-branch tokens never belong inside a parallel contact branch.
    if (kind === "or_branch" || isCoilKind(kind)) return;
    const el = withFreeInstanceNumber(createElement(kind), this.program);
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        return {
          ...rr,
          or_branches: rr.or_branches.map((b, i) =>
            i === branchIdx ? [...b, el] : b
          ),
        };
      }),
    };
  }

  /**
   * Unified ladder move (left/right/up/down) — matches canvas layout:
   *   [leading OR] → [series / inline parallel] → [coils]
   *
   * Hints: selected OR/∥ branch receives an element that enters from series.
   */
  moveInRung(rungId: string, elementId: string, dir: MoveDir) {
    // null = no branch selected → new bottom OR row; number = AND into that row
    const opts = {
      orBranchHint: this.selectedBranch,
      parBranchHint: this.selectedParallel?.branch ?? null,
      parGroupHint: this.selectedParallel?.groupId ?? null,
    };
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        const before = { elements: rr.elements, or_branches: rr.or_branches };
        const moved = moveInRung(rr.elements, rr.or_branches, elementId, dir, opts);
        if (!moved) return r;
        const changed =
          JSON.stringify(moved.elements) !== JSON.stringify(before.elements) ||
          JSON.stringify(moved.or_branches) !== JSON.stringify(before.or_branches);
        if (changed) {
          const from = findInRung(before.elements, before.or_branches, elementId)?.kind;
          const to = findInRung(moved.elements, moved.or_branches, elementId)?.kind;
          this.message =
            from === to
              ? "Przesunięto"
              : to === "series"
                ? "Przeniesiono z gałęzi do głównego szeregu"
                : "Przeniesiono do gałęzi równoległej";
        }
        return { ...rr, elements: moved.elements, or_branches: moved.or_branches };
      }),
    };
  }

  /** Whether a direction is available for the element (for button enable state). */
  canMoveInRung(rungId: string, elementId: string, dir: MoveDir): boolean {
    const r = this.program.rungs.find((x) => x.id === rungId);
    if (!r) return false;
    const rr = ensureOr(r);
    return canMoveInRung(rr.elements, rr.or_branches, elementId, dir, {
      orBranchHint: this.selectedBranch,
      parBranchHint: this.selectedParallel?.branch ?? null,
      parGroupHint: this.selectedParallel?.groupId ?? null,
    });
  }

  openElementEditor(rungId: string, element: LadderElement, orBranch: number | null = null) {
    this.editingRungId = rungId;
    this.selectedRungId = rungId;
    // Selecting the branch while editing makes the next insert/move do AND into it
    if (orBranch != null) {
      this.selectedBranch = orBranch;
      this.selectedParallel = null;
    } else {
      const r = this.program.rungs.find((x) => x.id === rungId);
      if (r) {
        const loc = findInRung(r.elements ?? [], r.or_branches ?? [], element.id);
        if (loc?.kind === "or") {
          this.selectedBranch = loc.branch;
          this.selectedParallel = null;
        } else if (loc?.kind === "par") {
          this.selectedBranch = null;
          this.selectedParallel = { groupId: loc.groupId, branch: loc.branch };
        }
      }
    }
    try {
      this.editingElement = JSON.parse(JSON.stringify(element)) as LadderElement;
    } catch {
      this.editingElement = { ...element } as LadderElement;
    }
    this.dialogOpen = true;
  }

  closeElementEditor() {
    this.dialogOpen = false;
    this.editingElement = null;
    this.editingRungId = null;
  }

  /** Per-element override label from program metadata (max 10). */
  labelFor(id: string): string {
    return this.program.metadata?.[`lbl:${id}`] ?? "";
  }

  /**
   * Label shown above a ladder element (max 10 chars):
   * 1) manual override in program metadata (`lbl:<id>`)
   * 2) PLC tag `name` for the element's primary address
   */
  labelForElement(el: {
    id: string;
    type: string;
    address?: Address;
    done_address?: Address | null;
    source?: Address;
    dest?: Address;
    a?: Address;
  }, symbols: PlcSymbol[] = this.symbols): string {
    // Labels of the program in the editor are not for elements of another one.
    const override = symbols === this.symbols ? this.labelFor(el.id).trim() : "";
    if (override) return override.slice(0, tagNameLength());
    const addr = this.resolveLabelAddress(el);
    if (!addr) return "";
    const sym = symbols.find((s) => s.area === addr.area && s.index === addr.index);
    return (sym?.name ?? "").trim().slice(0, tagNameLength());
  }

  private resolveLabelAddress(el: {
    type: string;
    address?: Address;
    done_address?: Address | null;
    source?: Address;
    dest?: Address;
    a?: Address;
  }): Address | null {
    if (el.address) return el.address;
    if (el.type === "move" && el.dest) return el.dest;
    if ((el.type === "math" || el.type === "compare") && el.a) return el.a;
    if (el.done_address) return el.done_address;
    if (el.dest) return el.dest;
    return null;
  }

  setElementLabel(id: string, label: string) {
    const trimmed = label.trim().slice(0, tagNameLength());
    const metadata = { ...(this.program.metadata ?? {}) };
    if (trimmed) metadata[`lbl:${id}`] = trimmed;
    else delete metadata[`lbl:${id}`];
    this.program = { ...this.program, metadata };
  }

  updateRungComment(rungId: string, comment: string) {
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) =>
        r.id === rungId ? { ...ensureOr(r), comment } : r
      ),
    };
  }

  // ── Insertion target + toolbar-driven editing ──────────────────────────────

  /** Select a network as the insertion target (main series). */
  selectRung(rungId: string) {
    this.selectedRungId = rungId;
    this.selectedBranch = null;
    this.selectedParallel = null;
  }

  /**
   * Open the program that contains a network, select it and ask the ladder
   * editor to scroll it into view (optionally highlighting one element).
   */
  jumpToRung(programId: string, rungId: string, elementId: string | null = null): boolean {
    const unit = this.programs.find((p) => p.id === programId);
    if (!unit || !unit.program.rungs.some((r) => r.id === rungId)) return false;
    this.activeProgramId = unit.id;
    this.view = "ladder";
    this.selectedRungId = rungId;
    this.selectedBranch = null;
    this.selectedParallel = null;
    this.rungFocusSeq += 1;
    this.rungFocusRequest = { rungId, elementId, seq: this.rungFocusSeq };
    return true;
  }

  /** Select a specific parallel OR branch of a network as the insertion target. */
  selectBranch(rungId: string, branchIdx: number) {
    this.selectedRungId = rungId;
    this.selectedBranch = branchIdx;
    this.selectedParallel = null;
  }

  /** Select a branch of an inline parallel group as the insertion target. */
  selectParallelBranch(rungId: string, groupId: string, branch: number) {
    this.selectedRungId = rungId;
    this.selectedBranch = null;
    this.selectedParallel = { groupId, branch };
  }

  /** Hides the warning until a kind of problem that is not hidden appears. */
  hideAuditBanner() {
    for (const key of auditProblemKeys(this.auditStatus)) this.hiddenAudit.add(key);
  }

  /** The audit log warning to keep on screen, else null. */
  get auditBanner(): AuditNotice | null {
    const keys = auditProblemKeys(this.auditStatus);
    if (keys.every((key) => this.hiddenAudit.has(key))) return null;
    return auditBannerNotice(this.auditStatus);
  }

  /** Currently selected network index, or -1. */
  /** The fault text to keep on screen while the engine is in FAULT, else null. */
  get faultBanner(): string | null {
    const s = this.status;
    return s?.run_state === "fault" ? faultText(s.fault_code, s.fault_message) : null;
  }

  get selectedRungIndex(): number {
    return this.program.rungs.findIndex((r) => r.id === this.selectedRungId);
  }

  /** Human-readable description of where the toolbar will insert. */
  get insertTargetLabel(): string {
    const i = this.selectedRungIndex;
    if (i < 0) return "new network";
    if (this.selectedParallel)
      return `Network ${i} · ∥${this.selectedParallel.branch} (AND)`;
    return this.selectedBranch != null
      ? `Network ${i} · OR${this.selectedBranch} (AND)`
      : `Network ${i} · series`;
  }

  /** Return the target rung id, creating + selecting a network when none exists. */
  private ensureTargetRung(): string {
    let id =
      this.selectedRungId ??
      this.program.rungs[this.program.rungs.length - 1]?.id ??
      null;
    if (!id) {
      this.addRung();
      id = this.program.rungs[this.program.rungs.length - 1]?.id ?? null;
    }
    if (id) this.selectedRungId = id;
    return id ?? "";
  }

  /** Insert an instruction (or a parallel branch) at the current target. */
  insertInstruction(kind: PaletteKind) {
    if (this.view !== "ladder") this.setView("ladder");
    const rungId = this.ensureTargetRung();
    if (!rungId) return;

    if (kind === "or_branch") {
      this.addOrBranch(rungId);
      const r = this.program.rungs.find((x) => x.id === rungId);
      this.selectedBranch = r ? r.or_branches.length - 1 : null;
      this.selectedParallel = null;
      this.message = "Added parallel OR branch — pick the next contact";
      return;
    }

    if (isCoilKind(kind)) {
      // Coils are outputs — always to the series output rail.
      this.addElement(rungId, kind);
      this.message = "Coil added on the output rail";
      return;
    }

    if (this.selectedParallel) {
      const { groupId, branch } = this.selectedParallel;
      const el = withFreeInstanceNumber(createElement(kind), this.program);
      this.program = {
        ...this.program,
        rungs: this.program.rungs.map((r) =>
          r.id === rungId
            ? { ...ensureOr(r), elements: addToParallelBranch(r.elements, groupId, branch, el) }
            : r
        ),
      };
      this.message = `Inserted ${kind} into parallel branch ∥${branch}`;
      return;
    }

    if (this.selectedBranch != null) {
      this.addToOrBranch(rungId, this.selectedBranch, kind);
      this.message = `Inserted ${kind} into OR${this.selectedBranch}`;
    } else {
      this.addElement(rungId, kind);
      this.message = `Inserted ${kind}`;
    }
  }

  /** New networks for some programs in one step, so one Undo takes them back. */
  replaceRungs(changes: ReadonlyMap<string, Rung[]>) {
    this.programs = this.programs.map((p) => {
      const rungs = changes.get(p.id);
      return rungs ? { ...p, program: { ...p.program, rungs } } : p;
    });
  }

  /** Watch items of an address without a tag; those with one follow the tag. */
  replaceWatchAddress(from: string, to: string) {
    for (const table of this.watchTables) {
      const items = table.sections.flatMap((s) => s.items);
      if (!items.some((i) => i.address === from) || items.some((i) => i.address === to)) continue;
      this.updateWatchTable(table.id, (t) => ({
        ...t,
        sections: t.sections.map((s) => ({
          ...s,
          items: s.items.map((i) => {
            const tagged = i.tagId && this.symbols.some((x) => x.id === i.tagId);
            return i.address === from && !tagged ? { ...i, address: to } : i;
          }),
        })),
      }));
    }
  }

  // ── Watch / Force tables ─────────────────────────────────────────────────

  private updateWatchTable(id: string, change: (table: WatchTable) => WatchTable) {
    this.watchTables = this.watchTables.map((t) => (t.id === id ? change(t) : t));
    this.watchAutoGenerated = false;
  }

  get watchDirty(): boolean {
    return (
      watchTablesContent(this.watchTables) !== this.watchSavedContent ||
      this.splitView !== this.savedSplitView ||
      this.splitRatio !== this.savedSplitRatio ||
      this.watchMode !== this.savedWatchMode ||
      this.watchDock !== this.savedWatchDock ||
      this.watchWidth !== this.savedWatchWidth ||
      this.watchFloating.x !== this.savedWatchFloating.x ||
      this.watchFloating.y !== this.savedWatchFloating.y ||
      this.watchFloating.width !== this.savedWatchFloating.width ||
      this.watchFloating.height !== this.savedWatchFloating.height
    );
  }

  private markWatchSaved() {
    this.watchSavedContent = watchTablesContent(this.watchTables);
    this.savedSplitView = this.splitView;
    this.savedSplitRatio = this.splitRatio;
    this.savedWatchMode = this.watchMode;
    this.savedWatchDock = this.watchDock;
    this.savedWatchWidth = this.watchWidth;
    this.savedWatchFloating = { ...this.watchFloating };
  }

  /** Dock the panel on the right, undock it as a floating window, or hide it. */
  setWatchDock(dock: WatchDock, quiet = false) {
    this.watchDock = dock;
    if (dock !== "hidden" && this.view === "watch") this.view = "ladder";
    this.splitView = dock === "docked" || dock === "floating";
    if (!quiet) {
      this.message =
        dock === "docked"
          ? "Watch / Force docked"
          : dock === "floating"
            ? "Watch / Force undocked"
            : "Watch / Force hidden";
    }
  }

  toggleWatchPanel() {
    this.setWatchDock(this.watchDock === "hidden" ? "docked" : "hidden");
  }

  setWatchWidth(width: number) {
    if (!Number.isFinite(width)) return;
    this.watchWidth = Math.max(260, Math.min(720, Math.round(width)));
  }

  setWatchFloating(patch: Partial<typeof this.watchFloating>) {
    if (this.watchDock !== "floating") return;
    const next = { ...this.watchFloating, ...patch };
    this.watchFloating = {
      x: Math.max(0, Math.round(next.x)),
      y: Math.max(0, Math.round(next.y)),
      width: Math.max(280, Math.min(1000, Math.round(next.width))),
      height: Math.max(240, Math.min(900, Math.round(next.height))),
    };
  }

  setWatchMode(mode: WatchViewMode) {
    this.watchMode = mode;
    this.message =
      mode === "work"
        ? "Watch / Force: tryb pracy (tylko podgląd i sterowanie)"
        : "Watch / Force: tryb edycji";
  }

  toggleSplitView() {
    this.splitView = !this.splitView;
    if (this.splitView && this.view === "watch") this.view = "ladder";
    this.message = this.splitView
      ? "Podzielono okno: program PLC po lewej, Watch / Force po prawej"
      : "Widok pełnoekranowy";
  }

  setSplitView(split: boolean) {
    if (this.splitView === split) return;
    this.splitView = split;
    if (split && this.view === "watch") this.view = "ladder";
  }

  setSplitRatio(ratio: number) {
    if (!Number.isFinite(ratio)) return;
    this.splitRatio = Math.max(0.2, Math.min(0.8, ratio));
  }

  get currentWatchTable(): WatchTable | null {
    return (
      this.watchTables.find((t) => t.id === this.selectedWatchTableId) ??
      this.watchTables[0] ??
      null
    );
  }

  private ensureSelectedWatchTable() {
    if (this.selectedWatchTableId && this.watchTables.some((t) => t.id === this.selectedWatchTableId)) return;
    if (this.watchTables.length === 0) {
      this.watchTables = [createWatchTable("Watch_Force_1", 4)];
      this.watchAutoGenerated = false;
    }
    this.selectedWatchTableId = this.watchTables[0]?.id ?? null;
  }

  openWatchTable(id?: string) {
    if (id && this.watchTables.some((t) => t.id === id)) this.selectedWatchTableId = id;
    else this.ensureSelectedWatchTable();
    if (this.watchDock === "hidden") this.watchDock = "docked";
  }

  get anyProjectDirty(): boolean {
    return this.programDirty || this.watchDirty;
  }

  /** Compact editor state used by the toolbar Undo/Redo history. */
  editorSnapshot(): string {
    // The plant and the visualization have a history of their own.
    const programs = ($state.snapshot(this.programs) as PlcProgramUnit[]).map((p) =>
      SCENE.some((key) => p.program.metadata?.[key] !== undefined) ? { ...p, program: { ...p.program, metadata: withScene(p.program.metadata, ["", ""]) } } : p,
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
    const scene = SCENE.map((key) => this.mainProgram.program.metadata?.[key] ?? "");
    this.programs = units.programs;
    this.mainProgramId = units.mainProgramId;
    if (scene.some(Boolean)) {
      const main = this.mainProgram.id;
      this.programs = this.programs.map((p) => (p.id === main ? { ...p, program: { ...p.program, metadata: withScene(p.program.metadata, scene) } } : p));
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

  addWatchTable(name?: string): string {
    const table = createWatchTable(name ?? `Watch_Force_${this.watchTables.length + 1}`, 4);
    this.watchTables = [...this.watchTables, table];
    this.selectedWatchTableId = table.id;
    this.watchAutoGenerated = false;
    this.message = `Added Watch / Force table: ${table.name}`;
    return table.id;
  }

  removeWatchTable(id: string) {
    this.watchTables = this.watchTables.filter((t) => t.id !== id);
    if (this.watchTables.length === 0) {
      this.watchTables = [createWatchTable("Watch_Force_1", 4)];
    }
    this.ensureSelectedWatchTable();
    this.watchAutoGenerated = false;
    this.message = "Usunięto tabelę Watch/Force";
  }

  renameWatchTable(id: string, name: string) {
    this.updateWatchTable(id, (t) => ({ ...t, name }));
  }

  setWatchColumns(id: string, columns: WatchColumns) {
    this.updateWatchTable(id, (t) => ({
      ...t,
      columns,
      columnWidths: resizeWidths(t.columnWidths, columns),
    }));
  }

  setWatchColumnWidth(id: string, index: number, width: number) {
    this.updateWatchTable(id, (t) => {
      const widths = resizeWidths(t.columnWidths, t.columns);
      if (index >= 0 && index < widths.length) widths[index] = clampColumnWidth(width);
      return { ...t, columnWidths: widths };
    });
  }

  addWatchSection(tableId: string, name?: string) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: [
        ...t.sections,
        { id: uid("ws"), name: name?.trim() || `Sekcja ${t.sections.length + 1}`, items: [] },
      ],
    }));
  }

  removeWatchSection(tableId: string, sectionId: string) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.filter((s) => s.id !== sectionId),
    }));
  }

  renameWatchSection(tableId: string, sectionId: string, name: string) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.map((s) => (s.id === sectionId ? { ...s, name } : s)),
    }));
  }

  addWatchItem(tableId: string, sectionId: string, rawAddress: string): boolean {
    const address = resolveWatchAddress(rawAddress, this.symbols);
    if (!address) {
      this.message = `Nieprawidłowy tag lub adres: ${rawAddress || "(puste)"}`;
      return false;
    }
    const table = this.watchTables.find((t) => t.id === tableId);
    if (!table) return false;
    const duplicate = table.sections.some((s) =>
      s.items.some((item) => item.address.toUpperCase() === address.toUpperCase()),
    );
    if (duplicate) {
      this.message = `Zmienna ${address} jest już w tej tabeli`;
      return false;
    }
    const parsed = parseVarString(address);
    const symbol = parsed
      ? this.symbols.find(
          (s) => s.area === parsed.address.area && s.index === parsed.address.index,
        )
      : undefined;
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.map((s) =>
        s.id === sectionId
          ? {
              ...s,
              items: [
                ...s.items,
                { id: uid("wi"), address, ...(symbol ? { tagId: symbol.id } : {}) },
              ],
            }
          : s,
      ),
    }));
    this.message = `Dodano ${address} do tabeli Watch/Force`;
    return true;
  }

  /**
   * Puts addresses in a section of the open table. Without a section they go to
   * the one for signals from the diagram, which is made when it is missing.
   * Addresses that the table already has are left out.
   */
  addWatchAddresses(
    addresses: string[],
    wanted?: string,
  ): { sectionId: string; added: string[]; skipped: string[] } | null {
    this.ensureSelectedWatchTable();
    const table = this.currentWatchTable;
    if (!table) return null;
    const known = new Set(table.sections.flatMap((s) => s.items.map((i) => i.address.toUpperCase())));
    const added = addresses.filter((a) => !known.has(a.toUpperCase()));
    const skipped = addresses.filter((a) => known.has(a.toUpperCase()));
    const target =
      table.sections.find((s) => s.id === wanted) ??
      table.sections.find((s) => s.name === WATCH_FROM_LADDER) ??
      // A table that is still empty needs no second section.
      (table.sections.every((s) => s.items.length === 0) ? table.sections[0] : undefined);
    const sectionId = target?.id ?? uid("ws");
    if (added.length === 0) return { sectionId, added, skipped };
    const items = added.map((address): WatchItem => {
      const at = parseVarString(address)?.address;
      const tag = at && this.symbols.find((s) => s.area === at.area && s.index === at.index);
      return { id: uid("wi"), address, ...(tag ? { tagId: tag.id } : {}) };
    });
    this.updateWatchTable(table.id, (t) => ({
      ...t,
      sections: target
        ? t.sections.map((s) =>
            s.id === target.id ? { ...s, collapsed: false, items: [...s.items, ...items] } : s,
          )
        : [...t.sections, { id: sectionId, name: WATCH_FROM_LADDER, items }],
    }));
    return { sectionId, added, skipped };
  }

  addAllSymbolsToWatchTable(tableId: string) {
    const table = this.watchTables.find((t) => t.id === tableId);
    if (!table) return;
    const existing = new Set(
      table.sections.flatMap((s) => s.items.map((item) => item.address.toUpperCase())),
    );
    const items = this.symbols
      .map((s) => ({
        address: s.address_display || formatAddress({ area: s.area, index: s.index }),
        tagId: s.id,
      }))
      .filter((item) => !existing.has(item.address.toUpperCase()))
      .map(({ address, tagId }) => ({ id: uid("wi"), address, tagId }));
    if (items.length === 0) {
      this.message = "Wszystkie tagi są już w tej tabeli Watch/Force";
      return;
    }
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: [...t.sections, { id: uid("ws"), name: "Wszystkie tagi", items }],
    }));
    this.message = `Dodano ${items.length} tagów do tabeli ${table.name}`;
  }

  removeWatchItem(tableId: string, sectionId: string, itemId: string) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.map((s) =>
        s.id === sectionId ? { ...s, items: s.items.filter((item) => item.id !== itemId) } : s,
      ),
    }));
  }

  private updateWatchItem(
    tableId: string,
    sectionId: string,
    itemId: string,
    change: (item: WatchItem) => WatchItem,
  ) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.map((s) =>
        s.id === sectionId
          ? { ...s, items: s.items.map((item) => (item.id === itemId ? change(item) : item)) }
          : s,
      ),
    }));
  }

  setWatchItemAccess(tableId: string, sectionId: string, itemId: string, access: WatchAccess) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({ ...item, access }));
  }

  setWatchItemColor(tableId: string, sectionId: string, itemId: string, colorId: string | null) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({
      ...item,
      colorId: colorId || null,
      colorWhen: item.colorWhen ?? "on",
    }));
  }

  setWatchItemColorWhen(
    tableId: string,
    sectionId: string,
    itemId: string,
    colorWhen: WatchColorCondition,
  ) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({ ...item, colorWhen }));
  }

  moveWatchItem(tableId: string, sectionId: string, itemId: string, direction: -1 | 1) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.map((s) => {
        if (s.id !== sectionId) return s;
        const from = s.items.findIndex((item) => item.id === itemId);
        const to = from + direction;
        if (from < 0 || to < 0 || to >= s.items.length) return s;
        const items = [...s.items];
        const [moved] = items.splice(from, 1);
        if (moved) items.splice(to, 0, moved);
        return { ...s, items };
      }),
    }));
  }

  moveWatchSection(tableId: string, sectionId: string, direction: -1 | 1) {
    this.updateWatchTable(tableId, (t) => {
      const from = t.sections.findIndex((s) => s.id === sectionId);
      const to = from + direction;
      if (from < 0 || to < 0 || to >= t.sections.length) return t;
      const sections = [...t.sections];
      const [moved] = sections.splice(from, 1);
      if (moved) sections.splice(to, 0, moved);
      return { ...t, sections };
    });
  }

  toggleWatchSectionCollapsed(tableId: string, sectionId: string) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      sections: t.sections.map((s) =>
        s.id === sectionId ? { ...s, collapsed: !s.collapsed } : s,
      ),
    }));
  }

  setWatchItemWriteMode(
    tableId: string,
    sectionId: string,
    itemId: string,
    writeMode: WatchWriteMode,
  ) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({ ...item, writeMode }));
  }

  private colorsOf(table: WatchTable): WatchColor[] {
    return table.colors?.length ? table.colors : defaultWatchColors();
  }

  setWatchColor(
    tableId: string,
    colorId: string,
    patch: Partial<Pick<WatchColor, "name" | "background" | "foreground">>,
  ) {
    this.updateWatchTable(tableId, (t) => ({
      ...t,
      colors: normalizeWatchColors(this.colorsOf(t)).map((c) =>
        c.id === colorId ? { ...c, ...patch } : c,
      ),
    }));
  }

  addWatchColor(tableId: string) {
    this.updateWatchTable(tableId, (t) => {
      const colors = normalizeWatchColors(this.colorsOf(t));
      let n = colors.length + 1;
      while (colors.some((c) => c.id === `c${String(n).padStart(2, "0")}`)) n++;
      const palette = defaultWatchColors();
      const sample = palette[(colors.length) % palette.length]!;
      colors.push({
        id: `c${String(n).padStart(2, "0")}`,
        name: `Kolor ${n}`,
        background: sample.background,
        foreground: sample.foreground,
      });
      return { ...t, colors };
    });
  }

  removeWatchColor(tableId: string, colorId: string) {
    this.updateWatchTable(tableId, (t) => {
      const colors = normalizeWatchColors(this.colorsOf(t));
      if (colors.length <= 1) return t;
      return {
        ...t,
        colors: colors.filter((c) => c.id !== colorId),
        sections: t.sections.map((s) => ({
          ...s,
          items: s.items.map((item) =>
            item.colorId === colorId ? { ...item, colorId: null } : item,
          ),
        })),
      };
    });
  }

  private resetWatchTablesForSymbols(symbols: PlcSymbol[]) {
    const tables = createDefaultWatchTables(symbols);
    this.watchTables = tables;
    this.selectedWatchTableId = tables[0]?.id ?? null;
    this.watchAutoGenerated = true;
    this.markWatchSaved();
  }

  private setWatchTables(tables: WatchTable[], selectedId: string | null, auto: boolean) {
    const normalized = normalizeWatchTables(tables);
    const final = normalized.length ? normalized : createDefaultWatchTables(this.symbols);
    this.watchTables = final;
    this.selectedWatchTableId =
      selectedId && final.some((t) => t.id === selectedId) ? selectedId : (final[0]?.id ?? null);
    this.watchAutoGenerated = auto;
    this.markWatchSaved();
  }

  // ── Project save / export / import / workspace catalog ──────────────────

  private layoutSnapshot(): ProjectLayout {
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

  private recordProjectDoc(doc: ProjectFile) {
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

  private ensureCatalogHasCurrent() {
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

  private workspaceSnapshot(): WorkspaceFile {
    return {
      schema: "plc-ladder-sim-workspace",
      version: 1,
      projects: $state.snapshot(this.projects) as ProjectFile[],
      favorites: [...this.favorites],
      ...(this.templates.length ? { templates: this.templates } : {}),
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
  private readonly workspaceSaves = new SaveQueue(() => this.writeWorkspace());

  private async writeWorkspace(): Promise<string | null> {
    const res = await api.saveWorkspace(JSON.stringify(this.workspaceSnapshot()));
    if (!res.ok) {
      const error = res.error ?? "save_workspace_file failed";
      this.message = `Workspace not saved: ${error}`;
      return error;
    }
    return null;
  }

  private projectSaves: Promise<unknown> = Promise.resolve();

  /** Save the whole project in the app data folder so the next launch restores it. */
  async saveProject(auto = false): Promise<string | null> {
    const doc = this.buildProjectFile();
    const contentAtStart = programsContent(this.programs);
    const watchAtStart = watchTablesContent(this.watchTables);
    if (typeof api.saveProject !== "function") {
      this.message = "Project not saved: save_project_file is unavailable";
      return "save_project_file unavailable";
    }
    const text = JSON.stringify(doc, null, 2);
    const save = () => api.saveProject(text);
    const saving = this.projectSaves.then(save, save);
    this.projectSaves = saving;
    const res = await saving;
    if (!res.ok) {
      const error = res.error ?? "save_project_file failed";
      this.message = auto
        ? `Auto-save failed: ${error}`
        : `Project not saved: ${error}`;
      return error;
    }
    this.savedContent = contentAtStart;
    if (watchTablesContent(this.watchTables) === watchAtStart) this.markWatchSaved();
    this.savedProjectAt = doc.savedAt;
    this.savedProjectPath = typeof res.data === "string" ? res.data : "";
    this.projectNameAtSave = doc.name;
    this.recordProjectDoc(doc);
    this.activeProjectId = doc.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    await this.persistWorkspace(false);
    this.message = auto ? `Auto-saved · ${doc.name}` : `Project saved · ${doc.name}`;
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
      this.message = "Project not saved as: the file could not be saved";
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
    this.message = `Saved project as ${safeName}.plcproj`;
  }

  /** With `replace` the file is the project itself and not a copy of it. */
  async importProjectJson(text: string, replace = false): Promise<boolean> {
    const parsed = parseProjectFile(text);
    if (parsed.error || !parsed.project) {
      this.message = `Project not imported. ${parsed.error ?? "invalid project file"}`;
      return false;
    }
    if (!(await unsaved.confirmDiscard(["program", "tags", "modbusMap", "allocation", "watchTables"]))) {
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
      this.message = `Project import: ${errors.join(" · ")}`;
      return false;
    }
    this.savedProjectAt = doc.savedAt;
    this.savedProjectPath = "";
    this.ensureCatalogHasCurrent();
    await this.persistWorkspace(false);
    this.message = this.withRestoreWarnings(`Imported project: ${doc.name}`);
    return true;
  }

  async importProjectFile(file: File): Promise<boolean> {
    return this.importProjectJson(await file.text());
  }

  /** Put the whole project from a saved or imported file into the app and PLC. */
  private restoreWarnings: string[] = [];

  private withRestoreWarnings(text: string): string {
    if (!this.restoreWarnings.length) return text;
    return `${text} · ${this.restoreWarnings.join(" · ")}`;
  }

  private async restoreProjectFile(doc: ProjectFile): Promise<string[]> {
    this.restoreWarnings = [];
    const isRunning = () => this.status?.running || this.status?.run_state === "run";
    if (isRunning()) await this.stop();
    if (isRunning()) return ["Symulacja nie zatrzymała się, więc nic nie zmieniono."];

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
        text: `Program call graph: ${flattened.errors.join("; ") || "invalid program graph"}`,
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
        const text = `Program: ${res.error ?? "update_program failed"}`;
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
        this.restoreWarnings.push(`Alokacja: ${cfg.error ?? "set_memory_config failed"}`);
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
        this.restoreWarnings.push(`Pamięć: ${cleared.error ?? "reset failed"}`);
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
      this.restoreWarnings.push(`Tagi: ${symRes.error ?? "set_symbols failed"}`);
    }

    const mapRes = await api.setModbusMap($state.snapshot(doc.modbusMap) as ModbusMapSnapshot);
    if (mapRes.ok) {
      this.modbusMap = mapRes.data ?? doc.modbusMap;
      unsaved.reload("modbusMap");
    } else {
      this.restoreWarnings.push(`Mapa Modbus: ${mapRes.error ?? "set_modbus_map failed"}`);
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
    return [];
  }

  private parseWorkspaceText(text: string): WorkspaceFile | null {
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
    const ids = new Set<string>();
    for (const item of r.projects) {
      const parsed = parseProjectFile(JSON.stringify(item));
      if (parsed.error || !parsed.project) continue;
      const id = parsed.project.id ?? stableProjectId(parsed.project.name, parsed.project.savedAt);
      parsed.project.id = id;
      if (ids.has(id)) continue;
      ids.add(id);
      projects.push(parsed.project);
    }
    if (!projects.length) return null;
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
      favorites,
      templates: parseTemplates(r.templates),
      lastProjectId: last,
      theme,
    };
  }

  private async tryRestoreWorkspace(): Promise<boolean> {
    if (typeof api.loadWorkspace !== "function") return false;
    let res;
    try {
      res = await api.loadWorkspace();
    } catch {
      return false;
    }
    if (!res.ok || !res.data) return false;
    const ws = this.parseWorkspaceText(res.data);
    if (!ws) {
      this.message = "Saved workspace could not be read";
      return false;
    }
    const targetId = ws.lastProjectId ?? ws.projects[0]?.id ?? null;
    const target = ws.projects.find((p) => p.id === targetId) ?? ws.projects[0]!;
    this.projects = ws.projects;
    this.favorites = ws.favorites;
    this.templates = parseTemplates(ws.templates);
    this.theme = ws.theme ?? "system";
    const errors = await this.restoreProjectFile(target);
    if (errors.length) {
      this.message = `Workspace restored with errors: ${errors.join(" · ")}`;
      return false;
    }
    this.activeProjectId = target.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    this.message = this.withRestoreWarnings(`Restored workspace · ${target.name}`);
    return true;
  }

  private async tryRestoreSavedProject(): Promise<boolean> {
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
      this.message = `Saved project could not be read: ${parsed.error ?? "invalid file"}`;
      return false;
    }
    const errors = await this.restoreProjectFile(parsed.project);
    if (errors.length) {
      this.message = `Saved project restored with errors: ${errors.join(" · ")}`;
      return false;
    }
    this.savedProjectPath = "";
    this.ensureCatalogHasCurrent();
    this.message = this.withRestoreWarnings(`Restored saved project · ${parsed.project.name}`);
    return true;
  }

  private async seedWorkspaceCatalog() {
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

  /** Keeps the saved networks on disk at once, without the open project's edits. */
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

  /** Open another project from favorites/catalog without losing the current one. */
  async openProject(id: string): Promise<boolean> {
    if (id === this.activeProjectId) {
      this.setView("ladder");
      return true;
    }
    if (this.busy) return false;
    const target = this.projects.find((p) => p.id === id);
    if (!target) {
      this.message = `Project not found: ${id}`;
      return false;
    }
    this.syncCurrentIntoCatalog();
    const persisted = await this.persistWorkspace(false);
    if (persisted) return false;
    const errors = await this.restoreProjectFile($state.snapshot(target) as ProjectFile);
    if (errors.length) {
      this.message = `Project switch failed: ${errors.join(" · ")}`;
      return false;
    }
    this.activeProjectId = target.id ?? this.projectId;
    this.lastProjectId = this.activeProjectId;
    this.view = "ladder";
    this.message = this.withRestoreWarnings(`Project opened · ${target.name}`);
    await this.persistWorkspace();
    return true;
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
    this.message = `Project duplicated · ${newName}`;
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
        if (errors.length) this.message = `Project restored with errors: ${errors.join(" · ")}`;
        else {
          this.activeProjectId = next.id ?? this.projectId;
          this.lastProjectId = this.activeProjectId;
        }
      }
    }
    await this.persistWorkspace(false);
    this.message = `Project deleted · ${target.name}`;
    return true;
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
      this.message = `Project name already used: ${clean}`;
      return false;
    }
    target.name = clean;
    if (this.activeProjectId === id || this.projectId === id) {
      this.projectId = id;
      this.projectName = clean;
      this.ensureCatalogHasCurrent();
    }
    void this.persistWorkspace();
    this.message = `Project renamed · ${clean}`;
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

  /** Close the active project view; the project stays in the workspace catalog. */
  async closeProject() {
    if (this.projects.length && this.activeProjectId) {
      this.syncCurrentIntoCatalog();
      await this.persistWorkspace(false);
    }
    this.activeProjectId = null;
    this.lastProjectId = null;
    this.setView("ladder");
    this.message = "Project closed";
  }

  setTheme(theme: ThemeMode) {
    this.theme = theme;
    void this.persistWorkspace();
    this.message = `Theme: ${theme}`;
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

  /**
   * Puts a program from TIA Portal into the open project. The Modbus map and the
   * watch tables stay; a copy of the project as it was goes into the catalog.
   */
  async replaceFromTia(content: TiaProject): Promise<string | null> {
    if (this.controller !== "siemens") return "Otwarty projekt nie jest projektem Siemens.";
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
    this.message = this.withRestoreWarnings(`Pobrano z TIA Portal · poprzedni stan: ${name}`);
    return null;
  }

  async newProject(
    name?: string,
    controller: Controller = "plc_sim",
    content?: TiaProject,
    watchTable: WatchTable = createWatchTable("Watch_Force_1", 4),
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
      layout: { splitView: false, splitRatio: 0.55, watchMode: "edit" },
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
      this.message = `New project failed: ${errors.join(" · ")}`;
      return;
    }
    this.activeProjectId = newId;
    this.lastProjectId = newId;
    this.view = "ladder";
    this.projectBefore = null;
    this.savedProjectAt = "";
    this.savedProjectPath = "";
    await this.persistWorkspace();
    this.message = `New project created · ${projectName}`;
  }

  isActive(id: string) {
    return this.activeElements.has(id);
  }

  isRungActive(id: string) {
    return this.activeRungs.has(id);
  }
}

function waterTankSeeds(): Seed[] {
  const seeds: Seed[] = [];
  for (const [index, value] of Object.entries(WATER_TANK_MEMORY_SEED.holdings)) {
    seeds.push({ area: "holding", index: Number(index), value });
  }
  for (const [index, value] of Object.entries(WATER_TANK_MEMORY_SEED.discretes)) {
    seeds.push({ area: "discrete", index: Number(index), value: value ? 1 : 0 });
  }
  return seeds;
}

function normalizeProgram(p: LadderProgram): LadderProgram {
  return {
    ...p,
    rungs: (p.rungs ?? []).map((r) => ({
      ...r,
      or_branches: r.or_branches ?? [],
      elements: r.elements ?? [],
      enabled: r.enabled !== false,
    })),
    metadata: p.metadata ?? {},
  };
}

/**
 * Equal text for equal programs: keys are sorted, and `null` reads like a
 * missing key, which is how Rust writes an empty field.
 */
function programContent(program: LadderProgram): string {
  return JSON.stringify(normalizeProgram(program), (_key, value: unknown) => {
    if (!value || typeof value !== "object" || Array.isArray(value)) return value;
    const fields = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(fields)
        .sort()
        .filter((key) => fields[key] != null)
        .map((key) => [key, fields[key]])
    );
  });
}

/** What the scan depends on: no comments, labels or names. */
function programsLogic(units: PlcProgramUnit[]): string {
  return JSON.stringify(
    units.map(({ id, calls, program }) => [
      id,
      calls,
      program.rungs.map((r) => [r.id, r.enabled !== false, r.or_branches ?? [], r.elements]),
    ]),
  );
}

const COIL_TYPES = new Set(["coil", "coil_negated", "coil_set", "coil_reset"]);

function isCoilKind(kind: string): boolean {
  return COIL_TYPES.has(kind);
}

export const plc = new PlcStore();

unsaved.register("program", {
  label: "Program (niewyeksportowany)",
  isDirty: () => plc.programDirty,
});

unsaved.register("watchTables", {
  label: "Watch / Force tables (not saved)",
  isDirty: () => plc.watchDirty,
});
