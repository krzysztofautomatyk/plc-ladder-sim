/** The application itself and the answer of every command. */
import type { Fault } from "../ipc/faults";

export type ThemeMode = "system" | "light" | "dark";

export interface CommandResult<T> {
  ok: boolean;
  data?: T | null;
  /** In the language of the window where the error has a code, else as the backend wrote it. */
  error?: string | null;
  fault?: Fault;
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

export type AppView =
  /** Nothing is open: the user picks from the tree. */
  | "none"
  | "ladder"
  | "tags"
  | "modbus"
  | "regmap"
  | "mcp"
  | "github"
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

/** A newer release, as Rust reports it. */
/** The project that this start was told to run on its own. */
export interface Autostart {
  path: string;
  /** The project file. */
  text: string;
  /** Left out: the usual ones. */
  port: number | null;
  cycle_ms: number | null;
  /** The file of the retained memory. */
  retain: string | null;
}

/** Whether the run goes on with the values of the last one; `detail` is for the log. */
export interface RetainedStart {
  restored: boolean;
  detail: string;
}

/** What the user should hear about at the start; each notice is given once. */
export interface StartNotices {
  /** Files that were damaged, so their copies from before the last saving were read. */
  recovered: string[];
  /** The record of a crash of the last run. */
  crash: string | null;
}

export interface UpdateInfo {
  version: string;
  current_version: string;
  notes: string;
}
