/** Everything the window knows about the simulator: the reactive fields of the store. */
import { messages } from "../messages.svelte";
import { settings } from "../settings.svelte";
import type { LadderTemplate } from "../../ladder/templates";
import {
  defaultActiveProgramId,
  migrateLegacyProgram,
  programsContent,
  stableProjectId,
} from "../../project/projectPrograms";
import type {
  AppView,
  AuditStatus,
  Controller,
  ExerciseProgress,
  ForceRecord,
  LadderElement,
  LogEntry,
  MemoryConfig,
  MemorySnapshot,
  ModbusMapSnapshot,
  ModbusStatus,
  PlcProgramUnit,
  PlcSymbol,
  ProjectFile,
  ProjectParts,
  Seed,
  SimStatus,
  ThemeMode,
  WatchDock,
  WatchTable,
  WatchViewMode,
} from "../../types";
import { createDefaultWatchTables } from "../../project/watchTables";
import { createWaterTankProgram } from "../../samples/waterTankProgram";
import { SvelteSet } from "svelte/reactivity";
import { emptyMemory } from "./helpers";
import type { EngineState } from "./helpers";

export class PlcState {
  /** Default project: dual-pump wet-well (not the small 4-rung demo). */
  protected initialUnits = migrateLegacyProgram(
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
  /** When each project was opened last, by its id. */
  openedAt = $state.raw<Record<string, string>>({});
  /** Networks saved for later use; they belong to the workspace, not to a project. */
  templates = $state.raw<LadderTemplate[]>([]);
  exerciseProgress = $state.raw<ExerciseProgress>({});
  /** Projects of the workspace file that this version cannot read. They are written back as they came. */
  unreadableProjects = $state.raw<unknown[]>([]);
  lastProjectId = $state<string | null>(null);
  activeProjectId = $state<string | null>(null);
  theme = $state<ThemeMode>("system");
  /** A setting of the application, not of a project. */
  get autoSaveEnabled(): boolean {
    return settings.now.autoSave;
  }
  set autoSaveEnabled(on: boolean) {
    settings.change({ autoSave: on });
  }
  /** Docked/floating/hidden Watch/Force panel (default docked, as in the IDE). */
  watchDock = $state<WatchDock>("docked");
  watchWidth = $state(360);
  watchFloating = $state({ x: 80, y: 80, width: 420, height: 640 });
  /** Increments when a whole project/program is loaded; clears Undo history. */
  historyEpoch = $state(0);
  // Always replaced as a whole, many times a second: nothing in them is watched on its own.
  memory = $state.raw<MemorySnapshot>(emptyMemory());
  /** Active process-image forces (overrides scan/Modbus reads until released). */
  forces = $state.raw<ForceRecord[]>([]);
  status = $state.raw<SimStatus | null>(null);
  // Reactive sets: a single SvelteSet instance mutated in place keeps power-flow
  // highlighting reactive without relying on whole-object reassignment.
  activeElements = new SvelteSet<string>();
  activeRungs = new SvelteSet<string>();
  selectedRungId = $state<string | null>(null);
  /** One-shot request from Search usage to scroll to a network/element. */
  rungFocusRequest = $state<{ rungId: string; elementId: string | null; seq: number } | null>(null);
  protected rungFocusSeq = 0;
  /** Insert target: which OR branch of the selected rung (null = main series). */
  selectedBranch = $state<number | null>(null);
  /** Insert target inside an inline parallel group (group id + branch index). */
  selectedParallel = $state<{ groupId: string; branch: number } | null>(null);
  /** The message on the screen. Writing it tells something that went well. */
  get message(): string {
    return messages.shown?.text ?? "";
  }
  set message(text: string) {
    messages.tell(text, false);
  }
  /** Tells something that went wrong; it stays until somebody closes it. */
  set problem(text: string) {
    messages.tell(text, true);
  }
  tell(text: string, problem: boolean) {
    messages.tell(text, problem);
  }
  /** Why the engine refused the editor program, shown on the networks it names. */
  compileError = $state<{ text: string; rungIds: string[] } | null>(null);
  private loadingProgram = $state(false);
  /** From the click on RUN to the answer, also between the load and the start. */
  protected starting = $state(false);
  get busy(): boolean {
    return this.loadingProgram || this.starting;
  }
  set busy(on: boolean) {
    this.loadingProgram = on;
  }
  /** A project is being put in, part by part. */
  applying = $state(false);
  /** What the last proposal replaced. */
  projectBefore = $state.raw<ProjectParts | null>(null);
  cycleMs = $state(20);
  view = $state<AppView>("none");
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
  logs = $state.raw<LogEntry[]>([]);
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

  protected unsubs: Array<() => void> = [];
  /** The window is gone: what arrives now is stopped at once. */
  protected gone = false;
  /** Fault that a scan event reported since `start()` sent its command. */
  protected faultSeen: EngineState | null = null;
  protected refreshInFlight = false;
  /** The request for the audit state in flight; there is at most one. */
  protected auditRequest: Promise<void> | null = null;
  /** State of the audit log file; `null` until the backend has answered. */
  auditStatus = $state<AuditStatus | null>(null);
  /** The last request failed, so `auditStatus` may be out of date. */
  auditUnknown = $state(false);
  /** Kinds of audit problems hidden with Hide; kept in memory only. */
  protected hiddenAudit = new SvelteSet<string>();
  /** Content as last loaded or exported; `$state`, because Export changes it alone. */
  protected savedContent = $state(programsContent(this.programs));
  /** Content that the backend last accepted, `null` when unknown. */
  protected acceptedContent: string | null = null;
  /** Logic of all programs at the last load, `null` when unknown. */
  /** The programs that the PLC got last, to go back to them. */
  protected loadedUnits = $state.raw<{ units: PlcProgramUnit[]; mainId: string } | null>(null);
  protected loadedLogic = $state.raw<string | null>(null);

  /** Watch / Force tables live at project level (Project tree → Watch / Force). */
  watchTables = $state<WatchTable[]>(createDefaultWatchTables([]));
  selectedWatchTableId = $state<string | null>(null);
  protected watchSavedContent = $state("");
  /** Tables were generated from the loaded program, not edited by the user yet. */
  protected watchAutoGenerated = true;
  /** Split centre: program/PLC pane left, Watch/Force table right. */
  splitView = $state(false);
  splitRatio = $state(0.55);
  /** Edit shows every control; work hides configuration and leaves live values. */
  watchMode = $state<WatchViewMode>("edit");
  protected savedSplitView = $state(false);
  protected savedSplitRatio = $state(0.55);
  protected savedWatchMode = $state<WatchViewMode>("edit");
  protected savedWatchDock = $state<WatchDock>("docked");
  protected savedWatchWidth = $state(360);
  protected savedWatchFloating = $state({ x: 80, y: 80, width: 420, height: 640 });

  /** Initial memory values saved with the project and written after reset. */
  seeds = $state<Seed[]>([]);
  savedProjectAt = $state("");
  savedProjectPath = $state("");
  protected projectNameAtSave = $state("");
}
