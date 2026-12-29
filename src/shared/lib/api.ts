/**
 * Tauri IPC helpers + browser mock fallback.
 */
import type { BlockDraft, EditedBlock } from "../../features/mirror/edit";
import type { PlantPicture, PlantPlan, PlantProblem, PlantSet } from "../../features/sim7/plant";
import type { S7Action, S7Applied, S7Live, S7Note, S7Offered, S7Origin, S7Probe, S7Reading, S7Effects, S7Mapped, S7Said, S7Signal, S7Status } from "../../features/sim7/types";
import type {
  DevicePicture,
  GsdFacts,
  MirrorCall,
  MirrorChanges,
  MirrorHit,
  MirrorIndex,
  MirrorItem,
  MirrorProblem,
  MirrorTable,
  MirrorUse,
  PlcInterface,
} from "../../features/mirror/types";
import type {
  AppInfo,
  AuditEntry,
  AuditReport,
  AuditStatus,
  CommandResult,
  ForceRecord,
  LadderProgram,
  LogEntry,
  McpCheck,
  MemArea,
  McpDecision,
  McpProposal,
  McpRole,
  McpStatus,
  MemoryConfig,
  MemoryConfigInfo,
  MemorySnapshot,
  ModbusMapSnapshot,
  ModbusStatus,
  PlcSymbol,
  ProgramInfo,
  ProjectLink,
  RecentFile,
  SavedFile,
  SimStatus,
  SymbolTableSnapshot,
  TracePoint,
  TraceRead,
  TiaAccess,
  TiaDifferences,
  TiaFinding,
  TiaImport,
  TiaInspection,
  TiaPreview,
  TiaProject,
  TiaRequest,
  TiaResult,
  TiaSide,
  TiaStatus,
  TiaTarget,
  UpdateInfo,
} from "./types";

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<CommandResult<T>> {
  try {
    const { invoke: tauriInvoke, isTauri } = await import("@tauri-apps/api/core");
    // The environment decides, never the error text: a failed IPC call in Tauri
    // must stay visible and must not turn into mock data.
    if (!isTauri()) return mockInvoke<T>(cmd, args);
    return await tauriInvoke<CommandResult<T>>(cmd, args);
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : String(e) };
  }
}

const mockForces: ForceRecord[] = [];
let mockSymbols: PlcSymbol[] = [];
const sameForce = (a: ForceRecord, b: ForceRecord) =>
  a.area === b.area && a.index === b.index && (a.bit ?? null) === (b.bit ?? null);

function mockInvoke<T>(cmd: string, _args?: Record<string, unknown>): CommandResult<T> {
  // No process image in the browser, and an error keeps hand-toggled values.
  // Not logged: the store asks twice a second.
  if (cmd === "get_memory_snapshot") {
    return { ok: false, error: "no process image in the browser" };
  }
  // The browser writes no log file. Not logged: the store asks every second.
  if (cmd === "get_audit_status") {
    return {
      ok: true,
      data: { path: null, problem: null, checked: false, break_line: null, unsaved: 0, outage: 0 } as T,
    };
  }
  // No server in the browser. Not logged: the store asks every second.
  if (cmd === "get_modbus_status") {
    return {
      ok: true,
      data: {
        enabled: false,
        running: false,
        port: 5020,
        bind: "127.0.0.1",
        write_enabled: false,
        last_error: "",
      } as T,
    };
  }
  // Nothing scans in the browser. Not logged: the chart asks many times a second.
  if (cmd === "set_trace_points") return { ok: true, data: 1 as T };
  if (cmd === "read_trace") {
    return { ok: true, data: { id: 1, next: 0, more: false, ms: [], starts: [], values: [] } as T };
  }
  // The simulated CPU runs in the backend. Not logged: the window asks for it when it opens.
  if (cmd === "s7_status") return { ok: false, error: "no simulated CPU in the browser" };
  // No server in the browser either.
  if (cmd.endsWith("_mcp_status")) return { ok: false, error: "no MCP server in the browser" };
  // Browser dev has no app data folder: keep the saved project in localStorage.
  if (cmd === "save_project_file") {
    const json = String(_args?.json ?? "");
    if (typeof localStorage !== "undefined") localStorage.setItem("plc-sim-project", json);
    return { ok: true, data: "localStorage" as T };
  }
  if (cmd === "load_project_file") {
    const json =
      typeof localStorage !== "undefined" ? localStorage.getItem("plc-sim-project") : null;
    return { ok: true, data: json as T };
  }
  if (cmd === "save_workspace_file") {
    const json = String(_args?.json ?? "");
    if (typeof localStorage !== "undefined") {
      try {
        localStorage.setItem("plc-sim-workspace", json);
      } catch (e) {
        return { ok: false, error: e instanceof Error ? e.message : String(e) };
      }
    }
    return { ok: true, data: "localStorage" as T };
  }
  if (cmd === "load_workspace_file") {
    const json =
      typeof localStorage !== "undefined" ? localStorage.getItem("plc-sim-workspace") : null;
    return { ok: true, data: json as T };
  }
  // TIA Portal is out of reach in the browser. Not logged: the store asks often.
  if (cmd === "tia_requests") return { ok: true, data: [] as T };
  if (cmd === "tia_set_project") return { ok: true, data: null as T };
  if (cmd.startsWith("tia_")) return { ok: false, error: "TIA Portal działa tylko z aplikacją desktopową" };
  // The browser has nothing to update.
  if (cmd === "check_update") return { ok: false, error: "no updates in the browser" };
  console.warn(`[mock] ${cmd}`, _args);
  if (cmd === "get_status") {
    return {
      ok: true,
      data: {
        running: false,
        run_state: "stop",
        cycle_ms: 20,
        scan_count: 0,
        last_scan_us: 0,
        program_hash: "mock",
        program_version: "0.0.0",
        modbus_port: 5020,
        modbus_enabled: false,
        modbus_running: false,
        modbus_error: "",
        fault_code: 0,
        fault_message: "",
      } as T,
    };
  }
  if (cmd === "get_symbols") {
    return { ok: true, data: { symbols: mockSymbols } as T };
  }
  if (cmd === "set_symbols") {
    mockSymbols = (_args?.symbols ?? []) as PlcSymbol[];
    return { ok: true, data: { symbols: mockSymbols } as T };
  }
  if (cmd === "get_modbus_map") {
    return {
      ok: true,
      data: {
        entries: [],
        identity_fallback: true,
        write_protect_mode: "strict",
      } as T,
    };
  }
  if (cmd === "set_modbus_map") {
    return { ok: true, data: (_args?.map ?? { entries: [], identity_fallback: true, write_protect_mode: "strict" }) as T };
  }
  if (cmd === "get_logs") {
    return { ok: true, data: [] as T };
  }
  if (cmd === "clear_logs") {
    return { ok: true, data: 0 as T };
  }
  if (cmd === "get_forces") {
    return { ok: true, data: [...mockForces] as T };
  }
  if (cmd === "set_force_value") {
    const rec: ForceRecord = {
      area: _args?.area as MemArea,
      index: Number(_args?.index ?? 0),
      bit: _args?.bit == null ? undefined : Number(_args.bit),
      value: Number(_args?.value ?? 0),
    };
    const at = mockForces.findIndex((f) => sameForce(f, rec));
    if (at >= 0) mockForces[at] = rec;
    else mockForces.push(rec);
    return { ok: true, data: rec as T };
  }
  if (cmd === "release_force_value") {
    const target: ForceRecord = {
      area: _args?.area as MemArea,
      index: Number(_args?.index ?? 0),
      bit: _args?.bit == null ? undefined : Number(_args.bit),
      value: 0,
    };
    const at = mockForces.findIndex((f) => sameForce(f, target));
    if (at >= 0) mockForces.splice(at, 1);
    return { ok: true, data: (at >= 0) as T };
  }
  if (cmd === "release_all_forces") {
    const n = mockForces.length;
    mockForces.length = 0;
    return { ok: true, data: n as T };
  }
  if (cmd === "get_memory_config" || cmd === "set_memory_config") {
    const def = { inputs: 128, outputs: 128, markers: 1024, data16: 1024, data32: 0, internal16: 1024, timers: 64, counters: 64 };
    const lim = { inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256 };
    const config = (cmd === "set_memory_config" && _args?.config) || def;
    return { ok: true, data: { config, limits: lim, register_pool: 4096 } as T };
  }
  return { ok: true, data: null as T };
}

/** What to read of a whole project of TIA Portal. */
export interface TiaScope {
  compile: boolean;
  hardware: boolean;
  drives: boolean;
  panels: boolean;
  /** An import from before: only what has changed since then is read. */
  before: string;
}

export interface TiaOrigin {
  processId: number;
  version: number;
  path: string;
}

export interface ToolsDone {
  kept: ReadProject;
  files: string[];
  notes: { what: string; text: string }[];
}

export interface ReadProject {
  id: string;
  mirror: MirrorIndex;
  changes: MirrorChanges | null;
}

export const api = {
  updateProgram: (program: LadderProgram) =>
    invoke<ProgramInfo>("update_program", { program }),
  checkProgram: (program: LadderProgram) => invoke<null>("check_program", { program }),
  loadDemo: () => invoke<ProgramInfo>("load_demo_program"),
  start: () => invoke<SimStatus>("start_simulation"),
  stop: () => invoke<SimStatus>("stop_simulation"),
  getMemory: (compact = true) =>
    invoke<MemorySnapshot>("get_memory_snapshot", { compact }),
  getStatus: () => invoke<SimStatus>("get_status"),
  // Tauri expects camelCase keys for snake_case command arguments.
  setCycleMs: (cycleMs: number) => invoke<number>("set_cycle_ms", { cycleMs }),
  setDiscrete: (address: number, value: boolean) =>
    invoke<boolean>("set_discrete_input", { address, value }),
  setCoil: (address: number, value: boolean) =>
    invoke<boolean>("set_coil", { address, value }),
  setHolding: (address: number, value: number) =>
    invoke<number>("set_holding_register", { address, value }),
  setMemoryBit: (address: number, value: boolean) =>
    invoke<boolean>("set_memory_bit", { address, value }),
  setMemoryWord: (address: number, value: number) =>
    invoke<number>("set_memory_word", { address, value }),
  getForces: () => invoke<ForceRecord[]>("get_forces"),
  setForceValue: (area: MemArea, index: number, bit: number | null, value: number) =>
    invoke<ForceRecord>("set_force_value", { area, index, bit, value }),
  releaseForceValue: (area: MemArea, index: number, bit: number | null) =>
    invoke<boolean>("release_force_value", { area, index, bit }),
  releaseAllForces: () => invoke<number>("release_all_forces"),
  setTracePoints: (points: TracePoint[]) => invoke<number>("set_trace_points", { points }),
  readTrace: (from: number) => invoke<TraceRead>("read_trace", { from }),
  exportJson: () => invoke<string>("export_program_json"),
  importJson: (json: string) => invoke<ProgramInfo>("import_program_json", { json }),
  exportBytecode: () => invoke<string>("export_program_bytecode"),
  importBytecode: (hexData: string) =>
    invoke<ProgramInfo>("import_program_bytecode", { hexData }),
  resetMemory: () => invoke<MemorySnapshot>("reset_memory"),
  getProgram: () => invoke<LadderProgram | null>("get_program"),
  getAudit: (limit = 50) => invoke<AuditEntry[]>("get_audit_entries", { limit }),
  exportAudit: () => invoke<AuditReport>("export_audit_report"),
  getAuditStatus: () => invoke<AuditStatus>("get_audit_status"),
  getSymbols: () => invoke<SymbolTableSnapshot>("get_symbols"),
  setSymbols: (symbols: PlcSymbol[]) => invoke<SymbolTableSnapshot>("set_symbols", { symbols }),
  upsertSymbol: (symbol: PlcSymbol) =>
    invoke<SymbolTableSnapshot>("upsert_symbol", { symbol }),
  removeSymbol: (id: string) => invoke<SymbolTableSnapshot>("remove_symbol", { id }),
  getModbusStatus: () => invoke<ModbusStatus>("get_modbus_status"),
  startModbus: () => invoke<ModbusStatus>("start_modbus"),
  stopModbus: () => invoke<ModbusStatus>("stop_modbus"),
  setModbusPort: (port: number) => invoke<ModbusStatus>("set_modbus_port", { port }),
  setModbusWriteEnabled: (allow: boolean) =>
    invoke<ModbusStatus>("set_modbus_write_enabled", { allow }),
  getModbusMap: () => invoke<ModbusMapSnapshot>("get_modbus_map"),
  setModbusMap: (map: ModbusMapSnapshot) =>
    invoke<ModbusMapSnapshot>("set_modbus_map", { map }),
  getMcpStatus: () => invoke<McpStatus>("get_mcp_status"),
  startMcp: () => invoke<McpStatus>("start_mcp"),
  stopMcp: () => invoke<McpStatus>("stop_mcp"),
  setMcpPort: (port: number) => invoke<McpStatus>("set_mcp_port", { port }),
  addMcpClient: (id: string, role: McpRole, tags: string[], days: number) =>
    invoke<{ token: string; status: McpStatus }>("add_mcp_client", { id, role, tags, days }),
  removeMcpClient: (id: string) => invoke<McpStatus>("remove_mcp_client", { id }),
  testMcp: (token: string | null) => invoke<McpCheck[]>("test_mcp", { token }),
  getMcpProposals: () => invoke<McpProposal[]>("get_mcp_proposals"),
  decideMcpProposal: (id: string, step: McpDecision, note: string) =>
    invoke<McpProposal[]>("decide_mcp_proposal", { id, step, note }),
  getLogs: (limit = 500, level = "trace") =>
    invoke<LogEntry[]>("get_logs", { limit, level }),
  clearLogs: () => invoke<number>("clear_logs"),
  getMemoryConfig: () => invoke<MemoryConfigInfo>("get_memory_config"),
  setMemoryConfig: (config: MemoryConfig) =>
    invoke<MemoryConfigInfo>("set_memory_config", { config }),
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  openProjectLink: (link: ProjectLink) => invoke<null>("open_project_link", { link }),
  saveTextFile: (name: string, content: string) =>
    invoke<SavedFile>("save_text_file", { name, content }),
  showSavedFile: () => invoke<null>("show_saved_file"),
  recentFiles: () => invoke<RecentFile[]>("recent_files"),
  forgetRecentFile: (path: string) => invoke<RecentFile[]>("forget_recent_file", { path }),
  /** Windows of the system; `null` when the user gives up. */
  pickTiaProject: () => invoke<string | null>("pick_tia_project"),
  openProjectFile: (path: string | null) => invoke<{ path: string; json: string } | null>("open_project_file", { path }),
  writeProjectFile: (json: string, ask: "always" | "if_new" | "never") =>
    invoke<string | null>("write_project_file", { json, ask }),
  saveProject: (json: string) => invoke<string>("save_project_file", { json }),
  loadSavedProject: () => invoke<string | null>("load_project_file"),
  saveWorkspace: (json: string) => invoke<string>("save_workspace_file", { json }),
  loadWorkspace: () => invoke<string | null>("load_workspace_file"),
  setUnsavedChanges: (unsaved: boolean) =>
    invoke<null>("set_unsaved_changes", { unsaved }),
  discardAndClose: () => invoke<null>("discard_and_close"),
  tiaStatus: () => invoke<TiaStatus>("tia_status"),
  tiaInspect: (processId: number, version: number) =>
    invoke<TiaInspection>("tia_inspect", { processId, version }),
  /** The program as Markdown for an AI chat; `item` is one block of the import with what it uses. */
  exportForAi: (project: TiaProject, siemens: boolean, mirror: string | null, wanted: { item: number | null; panels: boolean; language: string }) =>
    invoke<{ name: string; text: string; blocks: number; missing: number }>("export_for_ai", { project, siemens, mirror, wanted }),
  tiaSetProject: (project: TiaProject | null) => invoke<null>("tia_set_project", { project }),
  tiaCheck: (project: TiaProject) => invoke<TiaFinding[]>("tia_check", { project }),
  tiaPreview: (project: TiaProject, target: TiaTarget) =>
    invoke<TiaPreview>("tia_preview", { project, target }),
  tiaExport: (project: TiaProject, target: TiaTarget, hash: string, save: boolean, keepOld: boolean) =>
    invoke<TiaResult>("tia_export", { project, target, hash, save, keepOld }),
  tiaCreate: (
    project: TiaProject,
    target: { version: number; folder: string; name: string; cpu: string; order: string },
  ) => invoke<TiaResult>("tia_create", { project, target }),
  tiaImport: (target: TiaTarget, compile: boolean) =>
    invoke<TiaImport>("tia_import", { target, compile }),
  /** Devices, networks and all blocks: of a running TIA Portal, or of a project file. */
  tiaMirror: (origin: { processId: number; version: number; path: string }, scope: TiaScope) =>
    invoke<ReadProject>("tia_mirror", { origin, scope }),
  /** Several things of TIA Portal at once; `null` when no folder was chosen for the files. */
  tiaTools: (id: string, origin: TiaOrigin, what: string[], language: string) =>
    invoke<ToolsDone | null>("tia_tools", { id, origin, what, language }),
  tiaMirrorTable: (id: string, key: string) => invoke<MirrorTable>("tia_mirror_table", { id, key }),
  tiaMirrorBase: (id: string, key: string) => invoke<ReadProject>("tia_mirror_base", { id, key }),
  tiaTake: (origin: TiaOrigin, what: "aml" | "texts") =>
    invoke<{ messages: { level: string; text: string }[]; modified: boolean } | null>("tia_take", { origin, what }),
  tiaInterfaces: (origin: TiaOrigin) => invoke<PlcInterface[]>("tia_interfaces", { origin }),
  tiaCompareOnline: (id: string, origin: TiaOrigin, way: PlcInterface) =>
    invoke<ToolsDone>("tia_compare_online", { id, origin, way }),
  tiaMirrorCancel: () => invoke<boolean>("tia_mirror_cancel"),
  tiaMirrorSearch: (id: string, wanted: string, language: string) =>
    invoke<MirrorHit[]>("tia_mirror_search", { id, wanted, language }),
  tiaMirrorProblems: (id: string) => invoke<MirrorProblem[]>("tia_mirror_problems", { id }),
  /** The PLC tag tables with their content. */
  tiaMirrorTags: (id: string) => invoke<MirrorItem[]>("tia_mirror_tags", { id }),
  tiaMirrorPanels: (id: string, operand: string) => invoke<MirrorHit[]>("tia_mirror_panels", { id, operand }),
  /** Asks for the workbook with the alarms of a panel; `null` when the user gives up. */
  tiaMirrorAlarms: (id: string, panel: string) => invoke<ReadProject | null>("tia_mirror_alarms", { id, panel }),
  saveWorkbook: (name: string, sheets: { name: string; rows: string[][] }[]) =>
    invoke<string | null>("save_workbook", { name, sheets }),
  // The simulated CPU of Siemens.
  s7Load: (id: string, cpu: number) => invoke<S7Status>("s7_load", { id, cpu }),
  s7Unload: () => invoke<null>("s7_unload"),
  s7Status: () => invoke<S7Status>("s7_status"),
  s7Notes: () => invoke<S7Note[]>("s7_notes"),
  s7Control: (action: S7Action) => invoke<S7Status>("s7_control", { action }),
  s7Settings: (cycleMs: number, speed: number) => invoke<S7Status>("s7_settings", { cycleMs, speed }),
  s7Read: (names: string[]) => invoke<Array<S7Reading | null>>("s7_read", { names }),
  s7Write: (name: string, value: string) => invoke<null>("s7_write", { name, value }),
  s7Force: (name: string, value: string | null) => invoke<S7Status>("s7_force", { name, value }),
  s7ReleaseAll: () => invoke<S7Status>("s7_release_all"),
  s7Probes: (item: number) => invoke<S7Probe[]>("s7_probes", { item }),
  s7Live: (item: number | null, way: number) => invoke<S7Live>("s7_live", { item, way }),
  s7Ask: (conditions: string[], why: boolean) => invoke<S7Said[]>("s7_ask", { conditions, why }),
  s7SceneOffered: (project: string, plant: string, hmi: string) =>
    invoke<S7Offered | null>("s7_scene_offered", { project, plant, hmi }),
  s7SceneClose: (project: string, to: string, taken: boolean) =>
    invoke<boolean>("s7_scene_close", { project, to, taken }),
  /** Whether the scene of a file can be used at all. */
  s7SceneCheck: (plant: string, hmi: string) => invoke<null>("s7_scene_check", { plant, hmi }),
  /** Notes in the audit trail that a file has been taken up. */
  s7SceneImported: (file: string, plant: string, hmi: string) => invoke<null>("s7_scene_imported", { file, plant, hmi }),
  /** Where the program sets a variable. */
  s7Origins: (name: string) => invoke<S7Origin>("s7_origins", { name }),
  /** Inputs and outputs of the program with what is known about safety. */
  s7Signals: (id: string) => invoke<S7Signal[]>("s7_signals", { id }),
  s7SignalMap: (id: string, hmi: string) => invoke<S7Mapped>("s7_signal_map", { id, hmi }),
  s7Effects: () => invoke<S7Effects>("s7_effects"),
  s7SignalConfirmed: (names: string[], yes: boolean) => invoke<null>("s7_signal_confirmed", { names, yes }),
  s7Plant: (plan: PlantPlan | null) => invoke<PlantProblem[]>("s7_plant", { plan }),
  s7ApplySet: (set: PlantSet) => invoke<S7Applied>("s7_apply_set", { set }),
  s7SetBack: () => invoke<S7Applied>("s7_set_back"),
  s7SetApproved: (set: PlantSet) => invoke<null>("s7_set_approved", { set }),
  s7PlantPicture: () => invoke<PlantPicture | null>("s7_plant_picture"),
  s7PlantLaunch: () => invoke<null>("s7_plant_launch"),
  s7PlantCarry: (carrier: number, track: number, at: number) => invoke<null>("s7_plant_carry", { carrier, track, at }),
  s7PlantTrip: (drive: number, on: boolean) => invoke<null>("s7_plant_trip", { drive, on }),
  tiaEdit: (id: string, draft: BlockDraft) => invoke<EditedBlock>("tia_edit", { id, draft }),
  tiaRevert: (id: string, item: number) => invoke<EditedBlock>("tia_revert", { id, item }),
  tiaMirrorIndex: (id: string) => invoke<MirrorIndex>("tia_mirror_index", { id }),
  tiaMirrorCalls: (id: string) => invoke<MirrorCall[]>("tia_mirror_calls", { id }),
  tiaMirrorUses: (id: string, operand: string, inside: number | null) =>
    invoke<MirrorUse[]>("tia_mirror_uses", { id, operand, inside }),
  tiaPictures: (id: string, models: string[]) => invoke<Record<string, DevicePicture>>("tia_pictures", { id, models }),
  tiaGsd: (id: string) => invoke<GsdFacts[]>("tia_gsd", { id }),
  tiaSaveGsd: (id: string) => invoke<string | null>("tia_save_gsd", { id }),
  tiaMirrorItem: (id: string, item: number) => invoke<MirrorItem>("tia_mirror_item", { id, item }),
  tiaCompare: (project: TiaProject, target: TiaTarget, compile: boolean) =>
    invoke<TiaDifferences>("tia_compare", { project, target, compile }),
  tiaMerge: (project: TiaProject, target: TiaTarget, tia: string, choices: Record<string, TiaSide>) =>
    invoke<TiaProject>("tia_merge", { project, target, tia, choices }),
  tiaOpenCreated: (folder: boolean) => invoke<null>("tia_open_created", { folder }),
  tiaSideBySide: (session: TiaTarget | null) => invoke<null>("tia_side_by_side", { session }),
  tiaDefaultFolder: () => invoke<string>("tia_default_folder"),
  tiaAccess: () => invoke<TiaAccess>("tia_access"),
  tiaAddAccess: () => invoke<TiaAccess>("tia_add_access"),
  leaveWindows: (how: "restart" | "sign_out") => invoke<null>("leave_windows", { how }),
  tiaRequests: () => invoke<TiaRequest[]>("tia_requests"),
  tiaDecide: (id: string, done: boolean, note: string) =>
    invoke<TiaRequest[]>("tia_decide", { id, done, note }),
  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  downloadUpdate: () => invoke<UpdateInfo>("download_update"),
  installUpdate: () => invoke<null>("install_update"),
};

export async function listenUpdateProgress(
  handler: (downloaded: number, total: number | null) => void,
): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    return await listen<{ downloaded: number; total: number | null }>("app://update-progress", (e) =>
      handler(e.payload.downloaded, e.payload.total),
    );
  } catch {
    return () => {};
  }
}

/** What the worker for TIA Portal is doing. */
export async function listenTiaStage(handler: (stage: string) => void): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    return await listen<string>("tia://stage", (e) => handler(e.payload));
  } catch {
    return () => {};
  }
}

export async function listenScanTick(
  handler: (payload: unknown) => void
): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    const un = await listen("plc://scan-tick", (e) => handler(e.payload));
    return () => un();
  } catch {
    return () => {};
  }
}

export async function listenMemory(
  handler: (payload: unknown) => void
): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    const un = await listen("plc://memory", (e) => handler(e.payload));
    return () => un();
  } catch {
    return () => {};
  }
}

export async function listenFault(
  handler: (payload: unknown) => void
): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    const un = await listen("plc://fault", (e) => handler(e.payload));
    return () => un();
  } catch {
    return () => {};
  }
}

/** The window was asked to close while Rust knows of unsaved edits. */
export async function listenCloseRequested(handler: () => void): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    const un = await listen("app://close-requested", () => handler());
    return () => un();
  } catch {
    return () => {};
  }
}
