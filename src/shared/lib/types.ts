/** Shared TypeScript types mirroring the Rust PLC API. */

export type MemArea =
  | "coil"
  | "discrete"
  | "holding"
  | "input_reg"
  | "memory_bit"
  | "memory_word"
  /** Not memory: the index is the value itself, an operand of a box. */
  | "constant";
/** The PLC a project is written for. It decides the notation of the addresses. */
export type Controller = "plc_sim" | "siemens";
export type CmpOp = "eq" | "ne" | "gt" | "ge" | "lt" | "le";
export type MathOp = "add" | "sub" | "mul" | "div";
export type DataType = "bool" | "word" | "int" | "d_int" | "u_int";
export type ModbusTable = "coil" | "discrete" | "holding" | "input_reg";
/** How a Modbus matrix rule translates PLC ↔ Modbus. */
export type MappingType = "direct" | "bit_to_register" | "register_to_bit";
/** Per-rule write-protect deny behaviour (global SCADA write enable still required). */
export type WriteProtectMode = "strict" | "silent_drop";

export interface Address {
  area: MemArea;
  index: number;
  /** Bit 0–15 inside a holding/input word (e.g. R1.3). */
  bit?: number | null;
}

export type LadderElement =
  | { type: "contact_no"; id: string; address: Address }
  | { type: "contact_nc"; id: string; address: Address }
  | { type: "contact_rising"; id: string; address: Address }
  | { type: "contact_falling"; id: string; address: Address }
  | { type: "coil"; id: string; address: Address }
  | { type: "coil_negated"; id: string; address: Address }
  | { type: "coil_set"; id: string; address: Address }
  | { type: "coil_reset"; id: string; address: Address }
  | {
      type: "ton";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
    }
  | {
      type: "tof";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
    }
  | {
      type: "rto";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
      reset_address?: Address | null;
    }
  | {
      type: "ctu";
      id: string;
      preset: number;
      counter_index: number;
      done_address?: Address | null;
      reset_address?: Address | null;
    }
  | {
      type: "ctd";
      id: string;
      preset: number;
      counter_index: number;
      done_address?: Address | null;
      load_address?: Address | null;
    }
  | {
      type: "math";
      id: string;
      op: MathOp;
      a: Address;
      b: Address;
      dest: Address;
    }
  | { type: "move"; id: string; source: Address; dest: Address }
  | { type: "compare"; id: string; op: CmpOp; a: Address; b: Address }
  | { type: "wire"; id: string };

/** A parallel OR group placed inline within a rung's series (branches of contacts). */
export interface ParallelNode {
  type: "parallel";
  id: string;
  branches: LadderElement[][];
}

/** A node in a rung's series: a normal element or an inline parallel group. */
export type RungNode = LadderElement | ParallelNode;

export interface Rung {
  id: string;
  comment: string;
  elements: RungNode[];
  or_branches: LadderElement[][];
  enabled: boolean;
}

export interface LadderProgram {
  name: string;
  version: string;
  description: string;
  rungs: Rung[];
  metadata: Record<string, string>;
}

export type PlcRunState = "stop" | "run" | "fault";

/** One PLC program unit in a project. Main is the non-removable entry point. */
export interface PlcProgramUnit {
  id: string;
  name: string;
  kind: "main" | "program";
  description: string;
  /** Ordered program ids invoked after this program's own rungs. */
  calls: string[];
  program: LadderProgram;
}

export type ThemeMode = "system" | "light" | "dark";
export type WatchDock = "docked" | "floating" | "hidden";

/** Workspace catalog saved atomically in the app data folder (crash recovery). */
export interface WorkspaceFile {
  schema: "plc-ladder-sim-workspace";
  version: 1;
  projects: ProjectFile[];
  favorites: string[];
  /** Saved networks (`LadderTemplate`), checked when they are read. */
  templates?: unknown[];
  lastProjectId: string | null;
  theme?: ThemeMode;
}

export interface MemorySnapshot {
  coils: boolean[];
  discrete_inputs: boolean[];
  holding_registers: number[];
  input_registers: number[];
  memory_bits: boolean[];
  memory_words: number[];
  /** Timer ET (ms) by instance — always full bank in live snapshots. */
  timer_et?: number[];
  /** Timer done Q by instance. */
  timer_q?: boolean[];
  /** Counter CV by instance. */
  counter_cv?: number[];
  /** Counter done Q by instance. */
  counter_q?: boolean[];
  run_state: PlcRunState;
  scan_count: number;
  last_scan_us: number;
  cycle_ms: number;
  program_hash: string;
  program_version: string;
  fault_code: number;
  fault_message: string;
}

/** One active process-image force (overrides reads until released). */
export interface ForceRecord {
  area: MemArea;
  index: number;
  /** Bit 0–15 inside a word area; absent for whole words and bit areas. */
  bit?: number | null;
  value: number;
}

/** A signal of the time chart. */
export interface TracePoint {
  area: MemArea;
  index: number;
  bit: number | null;
}

/** Samples of the time chart, one of every scan. */
export interface TraceRead {
  /** Changes with every choice of signals. */
  id: number;
  next: number;
  more: boolean;
  ms: number[];
  /** Positions in `ms` before which the PLC did not run. */
  starts: number[];
  values: (number | null)[][];
}

export interface SimStatus {
  running: boolean;
  run_state: PlcRunState;
  cycle_ms: number;
  scan_count: number;
  last_scan_us: number;
  program_hash: string;
  program_version: string;
  modbus_port: number;
  modbus_enabled: boolean;
  modbus_running: boolean;
  modbus_error: string;
  fault_code: number;
  fault_message: string;
}

export interface ProgramInfo {
  name: string;
  version: string;
  hash: string;
  instruction_count: number;
}

export interface ScanTickEvent {
  scan_count: number;
  last_scan_us: number;
  cycle_ms: number;
  run_state: PlcRunState;
  active_elements: string[];
  active_rungs: string[];
  fault_code: number;
  fault_message: string;
}

export interface CommandResult<T> {
  ok: boolean;
  data?: T | null;
  error?: string | null;
}

export interface AuditEntry {
  id: string;
  sequence: number;
  timestamp: string;
  actor: string;
  action: string;
  detail: string;
  program_hash: string;
  prev_hash: string;
  entry_hash: string;
}

export interface AuditReport {
  generated_at: string;
  entry_count: number;
  chain_valid: boolean;
  head_hash: string;
  entries: AuditEntry[];
}

/** Why an entry could not be written to the log file. */
export type AuditWriteCause =
  | { type: "io"; error: string }
  | { type: "missing" }
  | { type: "changed" };

export type AuditProblem =
  | { type: "no_folder"; error: string }
  | { type: "folder"; folder: string; error: string }
  | { type: "unreadable"; error: string }
  | { type: "not_saving"; cause: AuditWriteCause };

/** State of the audit log file, as `get_audit_status` reports it. */
export interface AuditStatus {
  path: string | null;
  problem: AuditProblem | null;
  /** A file was there at startup and was read; a log just started is not checked. */
  checked: boolean;
  /** First break of the chain, as a line number of the file. */
  break_line: number | null;
  /** Entries held in memory that are not in the file. */
  unsaved: number;
  /** Raised each time writing starts to fail. */
  outage: number;
}

/** What a project for Siemens says of a tag besides its type. Left out: all as usual. */
export interface SiemensTag {
  retain: boolean;
  /** For HMI, OPC UA and the web API. */
  accessible: boolean;
  writable: boolean;
  visible: boolean;
  setpoint: boolean;
  /** Tag table; empty for the default one. */
  table: string;
}

export interface PlcSymbol {
  id: string;
  name: string;
  area: MemArea;
  index: number;
  data_type: DataType;
  comment: string;
  address_display: string;
  siemens?: SiemensTag | null;
}

export interface SymbolTableSnapshot {
  symbols: PlcSymbol[];
}

export interface ModbusStatus {
  enabled: boolean;
  running: boolean;
  port: number;
  bind: string;
  write_enabled: boolean;
  last_error: string;
}

/** An export in the Downloads folder. */
export interface SavedFile {
  name: string;
  path: string;
  /** The same file was there already. */
  unchanged: boolean;
}

export interface AppInfo {
  version: string;
  tauri_version: string;
  webview_version: string | null;
  os: string;
  arch: string;
  debug: boolean;
  data_folder: string | null;
}

export type ProjectLink = "repository" | "releases" | "documentation" | "issues" | "security";

export type McpRole = "viewer" | "engineer" | "operator" | "health";

export interface McpClient {
  id: string;
  role: McpRole;
  /** Tag ids, or `*` for all. */
  tags: string[];
  expires_at: string;
  expired: boolean;
}

export interface McpStatus {
  running: boolean;
  port: number;
  url: string;
  last_error: string;
  /** Kept in a file named by the environment; the window cannot change it. */
  read_only: boolean;
  config_path: string | null;
  clients: McpClient[];
  /** Newest first. */
  recent: { at: string; client: string | null; target: string; outcome: string }[];
  calls: number;
  refusals: number;
  /** Proposals that wait for the user. */
  waiting: number;
  /** Changes with every change of the proposals. */
  revision: number;
  /** A client has changed the imported project: `to` takes the place of each of `from`. */
  import: { from: string[]; to: string } | null;
  /** The import whose program is in the simulated S7 CPU; empty without one. */
  simulated: string;
  /** Projects with a simulation setup or a visualization of a client that waits, and its revision. */
  scenes?: [project: string, revision: string][];
}

/** A value that a project gives to the memory once, when it is applied. */
export interface Seed {
  area: MemArea;
  index: number;
  value: number;
}

/** The parts of a project that an AI client has written; `null` leaves a part as it is. */
export interface ProjectParts {
  program: LadderProgram | null;
  tags: PlcSymbol[] | null;
  seeds: Seed[];
  map: ModbusMapSnapshot | null;
}

/** `claim` and `release` stand around the loading of a proposal. */
export type McpDecision = "claim" | "release" | "applied" | "reject";

export interface McpProposal extends ProjectParts {
  id: string;
  client: string;
  at: string;
  state: "pending" | "applying" | "applied" | "rejected" | "superseded";
  note: string;
  title: string;
  summary: string;
  warnings: { at: string; message: string }[];
  /** The networks as text, with the names of the tags. */
  networks: string[];
  /** Program in the PLC when the proposal came. */
  base_hash: string;
}

export interface McpCheck {
  id: "clients" | "tags" | "engine" | "server" | "door" | "login" | "tools" | "read";
  state: "ok" | "warn" | "fail" | "skipped";
  detail: string;
}

export interface ModbusMapEntry {
  id: string;
  enabled: boolean;
  /** Default: direct (1:1). */
  mapping_type?: MappingType;
  symbol_name: string;
  plc_area: MemArea;
  /** PLC start index (serde alias of legacy plc_index). */
  plc_start: number;
  /** Bit offset 0–15 inside a word (RegisterToBit). */
  plc_bit_offset?: number;
  modbus_table: ModbusTable;
  /** First Modbus address (serde alias of legacy modbus_address). */
  modbus_start: number;
  /** Span on Modbus side (Direct ≥1; BitToRegister 1; RegisterToBit 16). */
  length?: number;
  /** When true, Modbus writes targeting this rule are denied. */
  is_write_protected?: boolean;
  comment: string;
}

export interface ModbusMapSnapshot {
  entries: ModbusMapEntry[];
  identity_fallback: boolean;
  /** Strict exception vs silent ACK when a rule is write-protected. */
  write_protect_mode?: WriteProtectMode;
}

export interface LogEntry {
  seq: number;
  ts: string;
  level: string;
  target: string;
  message: string;
  fields: string;
}

export interface MemoryConfig {
  inputs: number;
  outputs: number;
  markers: number;
  data16: number;
  data32: number;
  internal16: number;
  timers: number;
  counters: number;
}

export interface MemoryConfigInfo {
  config: MemoryConfig;
  limits: MemoryConfig;
  register_pool: number;
}

export type AppView =
  | "ladder"
  | "tags"
  | "modbus"
  | "regmap"
  | "mcp"
  | "tia"
  | "db"
  | "mirror"
  | "math"
  | "audit"
  | "watch"
  | "logs"
  | "diagnostics"
  | "memory"
  | "alloc";

export type WatchColumns = 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10;
export type WatchAccess = "ro" | "rw";
export type WatchColorCondition = "always" | "on" | "off";
/** How clicking a read/write bit works in the watch table. */
export type WatchWriteMode = "toggle" | "hold1" | "hold0";
/** Watch table screen: full editing or clean working view. */
export type WatchViewMode = "edit" | "work";

/** One named colour of a Watch/Force table: cell background + text colour. */
export interface WatchColor {
  id: string;
  name: string;
  background: string;
  foreground: string;
}

/**
 * Single source of truth for one variable slot in a Watch/Force table. A tag id
 * keeps the reference stable when the tag is renamed or moved in memory.
 */
export interface WatchItem {
  id: string;
  /** Canonical address (I0, Q4, M12, R20, MR3, IW0, TV0, CV0 …). */
  address: string;
  /** Stable PLC tag reference; address is the fallback for raw addresses. */
  tagId?: string;
  /** Access in this watch table: read only or read/write (force allowed). */
  access?: WatchAccess;
  /** Palette colour id used for this cell. */
  colorId?: string | null;
  /** When the cell colour applies: value on/1, off/0 or always. */
  colorWhen?: WatchColorCondition;
  /** Read/write bit behaviour: click toggles, or press-and-hold writes 1/0. */
  writeMode?: WatchWriteMode;
}

export interface WatchSection {
  id: string;
  name: string;
  items: WatchItem[];
  /** Section content hidden (Pokaż/Ukryj); the header remains visible. */
  collapsed?: boolean;
}

/** Top-level project definition shown under "Watch / Force tables". */
export interface WatchTable {
  id: string;
  name: string;
  columns: WatchColumns;
  /** Column widths in pixels; one entry per visible column. */
  columnWidths: number[];
  sections: WatchSection[];
  /** Per-table colour palette (16 defaults when omitted). */
  colors?: WatchColor[];
}

export interface ProjectLayout {
  /** Split centre: PLC/program left, Watch/Force table right. */
  splitView: boolean;
  /** Left pane share of the split width (0.2…0.8). */
  splitRatio: number;
  /** Last Watch/Force screen: full editor or clean work view. */
  watchMode?: WatchViewMode;
  /** How the Watch/Force panel is presented (default docked). */
  watchDock?: WatchDock;
  /** Width of the docked panel in pixels. */
  watchWidth?: number;
  /** Position/size of a floating Watch/Force panel. */
  watchFloating?: { x: number; y: number; width: number; height: number };
}

/** Complete saved/exported project (.plcproj / app data). Version 1 is migrated. */
/** A file that was used before: a project, or one of TIA Portal to import from. */
export interface RecentFile {
  path: string;
  name: string;
  kind: "project" | "tia";
  at: string;
  id: string;
  /** Whether it is still there. */
  found: boolean;
}

export interface ProjectFile {
  schema: "plc-ladder-sim-project";
  version: 1 | 2;
  /** Stable ProjectId (v2; v1 migrations derive a deterministic one). */
  id?: string;
  format?: "plcproj";
  savedAt: string;
  name: string;
  /** Left out in files from before 1.5: PLC Sim. */
  controller?: Controller;
  /** The CPU in TIA Portal of the last transfer. */
  tiaTarget?: TiaTarget;
  /** v2: all real PLC programs, Main included. */
  programs?: PlcProgramUnit[];
  mainProgramId?: string;
  /** Legacy mirror of the active user program (v1 compatibility). */
  program: LadderProgram;
  tags: PlcSymbol[];
  modbusMap: ModbusMapSnapshot;
  memoryConfig: MemoryConfig;
  seeds: Seed[];
  watchTables: WatchTable[];
  activeWatchTableId: string | null;
  layout?: ProjectLayout;
}

export type PaletteKind =
  | "contact_no"
  | "contact_nc"
  | "contact_rising"
  | "contact_falling"
  | "coil"
  | "coil_negated"
  | "coil_set"
  | "coil_reset"
  | "ton"
  | "tof"
  | "rto"
  | "ctu"
  | "ctd"
  | "math"
  | "move"
  | "compare"
  | "wire"
  | "or_branch";

/** The CPU of a project that is open in TIA Portal. */
export interface TiaTarget {
  processId: number;
  version: number;
  cpu: string;
}

export interface TiaSession {
  processId: number;
  version: number;
  project: string;
  withWindow: boolean;
}

export interface TiaStatus {
  installed: { version: number }[];
  sessions: TiaSession[];
  problem: { code: string; message: string } | null;
}

export interface TiaInspection {
  project: string;
  path: string;
  modified: boolean;
  cpus: { name: string; type: string; order: string; online: string }[];
}

export interface TiaFinding {
  level: "error" | "warning" | "info";
  at: string;
  message: string;
}

export interface TiaPreview {
  /** Stands for exactly this plan. */
  hash: string;
  /** Stands for the program that TIA Portal has now. */
  tia: string;
  project: string;
  steps: { name: string; kind: string; action: "create" | "replace" | "keep"; detail: string }[];
  findings: TiaFinding[];
  ready: boolean;
}

export interface TiaResult {
  objects: { name: string; action: string }[];
  errors: number;
  warnings: number;
  messages: { level: "error" | "warning"; path: string; text: string }[];
  saved: boolean;
  project: string;
  cpu: string;
  /** File of a new project. */
  path?: string;
  backup?: string | null;
  verified?: { equal?: number; different?: string[]; error?: string };
}

/** What the transfer needs from a project. */
export interface TiaProject {
  /** Tells an AI client's changes which project they belong to. */
  id?: string;
  name: string;
  programs: PlcProgramUnit[];
  tags: PlcSymbol[];
  seeds: Seed[];
}

export interface TiaImport {
  project: TiaProject;
  findings: TiaFinding[];
  networks: number;
  kept: number;
  /** Some blocks come only after TIA Portal has compiled the program. */
  uncompiled: boolean;
}

/** Whether Windows lets the user reach TIA Portal. */
export interface TiaAccess {
  user: string;
  group_exists: boolean;
  member: boolean;
  /** Counts for this sign-in. */
  active: boolean;
}

/** A block or a tag of the program here or of the one in TIA Portal. */
export interface TiaRow {
  key: string;
  name: string;
  kind: "OB" | "FC" | "tag";
  state: "same" | "changed" | "only_here" | "only_tia";
  here: string;
  tia: string;
}

export type TiaSide = "here" | "tia";

export interface TiaDifferences {
  rows: TiaRow[];
  tia: string;
  findings: TiaFinding[];
  uncompiled: boolean;
}

/** A transfer that an AI client asks for. */
export interface TiaRequest {
  id: string;
  client: string;
  at: string;
  direction: "to_tia" | "from_tia";
  target: TiaTarget;
  title: string;
  summary: string;
  state: "pending" | "done" | "rejected" | "superseded";
  note: string;
}

/** A newer release, as Rust reports it. */
export interface UpdateInfo {
  version: string;
  current_version: string;
  notes: string;
}
