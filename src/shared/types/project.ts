/** Projects, their files and the names of the addresses. */
import type { ThemeMode } from "./app";
import type { MemoryConfig } from "./engine";
import type { Controller, DataType, LadderProgram, MemArea } from "./ladder";
import type { ModbusMapSnapshot } from "./modbus";
import type { TiaTarget } from "./tia";
import type { WatchDock, WatchTable, WatchViewMode } from "./watch";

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

/** Workspace catalog saved atomically in the app data folder (crash recovery). */
export interface WorkspaceFile {
  schema: "plc-ladder-sim-workspace";
  version: 1;
  projects: ProjectFile[];
  /** Entries that could not be read as a project, kept as they came. */
  unreadable?: unknown[];
  /** Only for versions before 1.17, which had a list of them. */
  favorites: string[];
  /** When each project was opened last. */
  opened?: Record<string, string>;
  /** Saved networks (`LadderTemplate`), checked when they are read. */
  templates?: unknown[];
  /** What was done of the exercises, by their ids. */
  exercises?: ExerciseProgress;
  lastProjectId: string | null;
  theme?: ThemeMode;
}

/** How often it was checked, and when it passed for the first time. */
export type ExerciseProgress = Record<string, { tries: number; done?: string }>;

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

/** An export in the Downloads folder. */
export interface SavedFile {
  name: string;
  path: string;
  /** The same file was there already. */
  unchanged: boolean;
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

/** A remark of a transfer over PLCopen XML, in the words of the backend. */
export interface PlcopenFinding {
  level: "error" | "warning" | "info";
  at: string;
  message: string;
}
