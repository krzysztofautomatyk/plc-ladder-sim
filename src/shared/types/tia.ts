/** The connection with TIA Portal. */
import type { MirrorChanges, MirrorIndex } from "./mirror";
import type { PlcProgramUnit, PlcSymbol, Seed } from "./project";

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
