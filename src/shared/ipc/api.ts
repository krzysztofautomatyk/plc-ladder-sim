/**
 * Every command of the backend, one function each.
 *
 * All of them answer with `CommandResult`. In a browser without Tauri the
 * answers come from `mock.ts`. A new command goes here, into
 * `src-tauri/src/lib.rs` and into `src-tauri/src/commands/tests/registry.rs`.
 */
import { invoke } from "./invoke";
import type { BlockDraft, EditedBlock, EditedBlocks } from "../types/mirror";
import type {
  GithubAccount,
  GithubArrival,
  GithubBranch,
  GithubChange,
  GithubCompared,
  GithubHolds,
  GithubPage,
  GithubPoint,
  GithubProject,
  GithubPulled,
  GithubRepository,
  GithubSide,
  GithubSpot,
  GithubStatus,
  GithubVersion,
} from "../types/github";
import type { PlantPicture, PlantPlan, PlantProblem, PlantSet } from "../types/plant";
import type {
  S7Action,
  S7Applied,
  S7Live,
  S7Note,
  S7Offered,
  S7Origin,
  S7Order,
  S7Outcome,
  S7Recording,
  S7TrialStep,
  S7Probe,
  S7Point,
  S7Reading,
  S7Effects,
  S7Mapped,
  S7Said,
  S7Signal,
  S7Change,
  S7Status,
} from "../types/s7";
import type {
  DevicePicture,
  GsdFacts,
  MirrorCall,
  MirrorHit,
  MirrorIndex,
  MirrorItem,
  MirrorProblem,
  MirrorTable,
  MirrorUse,
  PlcInterface,
} from "../types/mirror";
import type {
  AppInfo,
  AuditEntry,
  AuditReport,
  AuditStatus,
  CommandResult,
  ExerciseStep,
  ExerciseVerdict,
  ForceRecord,
  LadderProgram,
  LogEntry,
  Autostart,
  RetainedStart,
  StartNotices,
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
  TiaScope,
  TiaOrigin,
  ToolsDone,
  PlcopenFinding,
  ReadProject,
  UpdateInfo,
} from "../types";

export const api = {
  updateProgram: (program: LadderProgram) =>
    invoke<ProgramInfo>("update_program", { program }),
  checkProgram: (program: LadderProgram) => invoke<null>("check_program", { program }),
  /** Runs a program through the steps of an exercise, apart from the simulation. */
  gradeExercise: (program: LadderProgram, steps: ExerciseStep[]) =>
    invoke<ExerciseVerdict>("grade_exercise", { program, steps }),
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
  getStartNotices: () => invoke<StartNotices>("get_start_notices"),
  /** Puts the values of the last run into the memory; `null` unless the start names a file for them. */
  restoreRetained: () => invoke<RetainedStart | null>("restore_retained"),
  /** `null` unless the application was started with `PLC_SIM_AUTOSTART`. */
  getAutostart: () => invoke<Autostart | null>("get_autostart"),
  logWindowError: (message: string) => invoke<null>("log_window_error", { message }),
  /** `null` when the user gives up. */
  saveDiagnostics: () => invoke<string | null>("save_diagnostics"),
  clearLogs: () => invoke<number>("clear_logs"),
  getMemoryConfig: () => invoke<MemoryConfigInfo>("get_memory_config"),
  setMemoryConfig: (config: MemoryConfig) =>
    invoke<MemoryConfigInfo>("set_memory_config", { config }),
  setZoom: (percent: number) => invoke<null>("set_zoom", { percent }),
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  openProjectLink: (link: ProjectLink) => invoke<null>("open_project_link", { link }),
  saveTextFile: (name: string, content: string) =>
    invoke<SavedFile>("save_text_file", { name, content }),
  showSavedFile: () => invoke<null>("show_saved_file"),
  recentFiles: () => invoke<RecentFile[]>("recent_files"),
  forgetRecentFile: (path: string) => invoke<RecentFile[]>("forget_recent_file", { path }),
  /** Windows of the system; `null` when the user gives up. */
  pickTiaProject: () => invoke<string | null>("pick_tia_project"),
  /** With `copy` the file does not become the place of the project. */
  openProjectFile: (path: string | null, copy: boolean) =>
    invoke<{ path: string; json: string; import_problem?: string | null } | null>("open_project_file", { path, import: copy }),
  writeProjectFile: (json: string, ask: "always" | "if_new" | "never" | "copy" | "over") =>
    invoke<string | null>("write_project_file", { json, ask }),
  /** GitHub: errors are single words, which `features/github/words.ts` explains. */
  githubStatus: (json: string | null) => invoke<GithubStatus>("github_status", { json }),
  githubSignIn: (token: string) => invoke<GithubAccount>("github_sign_in", { token }),
  githubSignInTool: () => invoke<GithubAccount>("github_sign_in_tool"),
  githubDevice: () => invoke<{ code: string; expires_in: number }>("github_device"),
  githubDeviceDone: () => invoke<GithubAccount>("github_device_done"),
  githubDeviceStop: () => invoke<null>("github_device_stop"),
  githubSignOut: () => invoke<null>("github_sign_out"),
  githubRepositories: () => invoke<GithubRepository[]>("github_repositories"),
  githubContents: (names: string[]) => invoke<Record<string, GithubHolds>>("github_contents", { names }),
  githubCreate: (json: string, name: string, description: string, isPrivate: boolean) =>
    invoke<string>("github_create", { json, name, description, private: isPrivate }),
  githubConnect: (json: string, name: string) => invoke<null>("github_connect", { json, name }),
  githubCommit: (json: string, message: string) => invoke<string>("github_commit", { json, message }),
  githubPush: (project: string) => invoke<null>("github_push", { project }),
  githubFetch: (project: string) => invoke<null>("github_fetch", { project }),
  /** `seen`: the version on GitHub that the choices are about. */
  githubMerge: (json: string, choices: Record<string, GithubSide>, seen: string | null, message: string) =>
    invoke<GithubPulled>("github_merge", { json, choices, seen, message }),
  githubAccept: (project: string, version: string) => invoke<null>("github_accept", { project, version }),
  githubHistory: (project: string, skip: number, count: number) =>
    invoke<GithubVersion[]>("github_history", { project, skip, count }),
  githubChanges: (project: string, version: string) => invoke<GithubChange[]>("github_changes", { project, version }),
  githubBranches: (project: string) => invoke<GithubBranch[]>("github_branches", { project }),
  githubCompare: (json: string, from: GithubPoint, to: GithubPoint) => invoke<GithubCompared>("github_compare", { json, from, to }),
  githubVersion: (project: string, version: string) => invoke<GithubProject>("github_version", { project, version }),
  /** Without a version the newest one is open. */
  githubVisit: (json: string, version: string | null) => invoke<null>("github_visit", { json, version }),
  githubArrive: (name: string, spot: GithubSpot | null) => invoke<GithubArrival>("github_arrive", { name, spot }),
  githubSaveVersion: (project: string, version: string) => invoke<string | null>("github_save_version", { project, version }),
  githubArrived: (project: string) => invoke<null>("github_arrived", { project }),
  githubUnlink: (project: string) => invoke<null>("github_unlink", { project }),
  githubPage: (page: GithubPage) => invoke<null>("github_page", { page }),
  saveProject: (json: string) => invoke<string>("save_project_file", { json }),
  loadSavedProject: () => invoke<string | null>("load_project_file"),
  saveWorkspace: (json: string) => invoke<string>("save_workspace_file", { json }),
  saveBlockDrafts: (json: string) => invoke<null>("save_block_drafts", { json }),
  loadBlockDrafts: () => invoke<string | null>("load_block_drafts"),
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
  /** Puts the packing line of the application into the archive of imports. */
  s7Example: (language: "pl" | "en") =>
    invoke<{ archived: ReadProject; texts: { plant: string; hmi: string } }>("s7_example", { language }),
  s7Load: (id: string, cpu: number) => invoke<S7Status>("s7_load", { id, cpu }),
  /** The running CPU goes on with this program, if it is in order. */
  s7Change: (id: string, cpu: number) => invoke<S7Change>("s7_change", { id, cpu }),
  s7Unload: () => invoke<null>("s7_unload"),
  s7Status: () => invoke<S7Status>("s7_status"),
  s7Notes: () => invoke<S7Note[]>("s7_notes"),
  s7Control: (action: S7Action) => invoke<S7Status>("s7_control", { action }),
  s7Settings: (cycleMs: number, speed: number) => invoke<S7Status>("s7_settings", { cycleMs, speed }),
  exportPlcopen: (project: TiaProject) => invoke<{ xml: string; findings: PlcopenFinding[]; networks: number }>("export_plcopen", { project }),
  importPlcopen: (text: string) =>
    invoke<{ project: TiaProject; findings: PlcopenFinding[]; networks: number; skipped: number }>("import_plcopen", { text }),
  setLanguage: (language: "pl" | "en") => invoke<null>("set_language", { language }),
  s7Read: (names: string[]) => invoke<Array<S7Reading | null>>("s7_read", { names }),
  s7Curves: (names: string[]) => invoke<Array<S7Point[] | null>>("s7_curves", { names }),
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
  /** Begins a recording of single scans; null ends the one that goes on. */
  s7Record: (order: S7Order | null) => invoke<S7Recording | null>("s7_record", { order }),
  s7Recording: () => invoke<S7Recording | null>("s7_recording"),
  /** Runs a test on a copy of the CPU, in virtual time. */
  s7Trial: (id: string, cpu: number, plan: unknown, trial: { name: string; present?: boolean; steps: S7TrialStep[]; watch: string[] }) =>
    invoke<S7Outcome>("s7_trial", { id, cpu, plan, trial }),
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
  /** Several blocks as one change of the project: all of them, or none. */
  tiaEditAll: (id: string, drafts: BlockDraft[]) => invoke<EditedBlocks>("tia_edit_all", { id, drafts }),
  tiaPlanBlocks: (id: string, items: number[], target: TiaTarget) => invoke<TiaPreview>("tia_plan_blocks", { id, items, target }),
  tiaSendBlocks: (id: string, items: number[], target: TiaTarget, hash: string, save: boolean, keepOld: boolean) =>
    invoke<{ result: TiaResult; archived: ReadProject }>("tia_send_blocks", { id, items, target, hash, save, keepOld }),
  tiaRevert: (id: string, item: number) => invoke<EditedBlock>("tia_revert", { id, item }),
  /** The user takes up, or not, what an AI client has changed in the open import. */
  tiaDecideImport: (to: string, taken: boolean) => invoke<boolean>("tia_decide_import", { to, taken }),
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
