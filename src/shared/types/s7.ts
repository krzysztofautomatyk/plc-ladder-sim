/** The simulated CPU of Siemens as `src-tauri/src/s7/sim.rs` hands it out. */

export type S7State = "empty" | "stop" | "run" | "pause" | "fault";
export type S7Action = "run" | "pause" | "stop" | "step" | "cold" | "warm" | "save" | "restore";

export interface S7Event {
  kind: string;
  text: string;
  block: string;
  item: number;
  network: number;
  line: number;
  at_ms: number;
  stopped: boolean;
  times: number;
}

export interface S7Status {
  state: S7State;
  mirror: string;
  cpu: string;
  scans: number;
  nowMs: number;
  clock: string;
  cycleMs: number;
  /** 0 is as fast as it can. */
  speed: number;
  pace: number;
  scanUs: number;
  scanUsMax: number;
  events: S7Event[];
  forces: [name: string, value: string][];
  saved: boolean;
  notes: number;
  blocks: number;
  /** The set whose values can be taken back. */
  set: string | null;
  /** What that set has written, with the origins; the set may have been changed since. */
  written: [name: string, origin: string][];
}

/** Why the running CPU does not take a changed program. */
export interface S7Reason {
  /** As of a note or, with `stops`, of an event; `force` is a forced variable that is gone. */
  kind: string;
  text: string;
  block: string;
  item: number;
  network: number;
  /** The trial on a copy has ended with it. */
  stops: boolean;
}

/** A changed program for the running CPU; with a refusal nothing has changed. */
export interface S7Change {
  refused: S7Reason[];
  /** Variables that begin with their start value. */
  fresh: string[];
  /** Data blocks with another structure. */
  changed: string[];
  /** Sequences that have lost an active step. */
  steps: string[];
  events: S7Event[];
  plant: string[];
  status: S7Status;
}

/** Why a variable of a set cannot be written. */
export interface S7Refusal {
  to: string;
  why: "missing" | "value" | "forced" | "twice";
}

/** What a set has done; with a refusal nothing was written. */
export interface S7Applied {
  refused: S7Refusal[];
  values: [to: string, before: string, after: string][];
}

/** Lowest, highest and last value of a quarter of a second. */
export type S7Point = [low: number, high: number, last: number];

export interface S7Reading {
  value: string;
  type: string;
  forced: boolean;
}

/** What the simulator leaves out or does differently. */
export interface S7Note {
  kind: string;
  text: string;
  item: number;
  network: number;
}

/** Where a value of a block belongs: a pin of a box, or a place in a text. */
export interface S7Probe {
  net: number;
  part: number;
  pin: string;
  line: number;
  col: number;
  /** `T3`, `S2C` or `S2V` in a sequence. */
  of: string;
  /** Data type of the value, empty for a text. */
  type: string;
}

export interface S7Way {
  caller: string;
  item: number;
  network: number;
  instance: string;
}

export interface S7Live {
  ways: S7Way[];
  chosen: number;
  values: (string | null)[];
}

/** What a condition says now. */
export interface S7Said {
  value: string;
  holds: boolean;
  /** What of it the program does not have. */
  error: string | null;
  /** The signals that it waits for. */
  missing: S7Missing[];
}

export interface S7Missing {
  name: string;
  value: string;
  /** `TRUE`, `FALSE`, or a comparison such as `= 5 (5)`. */
  wanted: string;
  /** One of several ways: another one in its place does as well. */
  choice?: boolean;
}

/** A place in the program that sets a variable. */
export interface S7Writer {
  item: number;
  network: number;
  how: "assign" | "set" | "reset" | "value" | "text" | "step";
  at: string;
  /** The variable as it is called there. */
  operand: string;
  /** Empty if it cannot be told. */
  condition: string;
  edge: boolean;
  needs: string[];
  line: number;
  text: string;
}

export interface S7Origin {
  writers: S7Writer[];
  /** The block that sets it has no code in the import. */
  closed: string;
}

/** A setup or a visualization that an AI client has saved. */
export interface S7Offered {
  to: string;
  client: string;
  /** The user has changed something as well, so they decide. */
  conflict: boolean;
  texts: { plant: string; hmi: string };
}

/** An input or output of the program, as `src-tauri/src/s7/signals.rs` lists it. */
export interface S7Signal {
  /** As conditions write it: `"Tag"`. */
  name: string;
  /** The other channel of the same device. */
  second: string;
  type: string;
  address: string;
  comment: string;
  shape: "input" | "output" | "value" | "net";
  device: string;
  module: string;
  /** `config`: its module is a fail-safe one. `name`: only its name or comment says so. */
  safety: "" | "config" | "name";
  what: string;
  unit: string;
  spare: boolean;
}

/** The drawing with all signals on their map. */
export interface S7Mapped {
  hmi: string;
  shown: number;
  listed: number;
  left: number;
}

/** What a contact of the safety circuit does when it changes. */
export interface S7Effect {
  name: string;
  label: string;
  /** The value that it was given for the trial. */
  value: string;
  drives: string[];
  changed: string[];
}

export interface S7Effects {
  sources: S7Effect[];
  /** Drives that had no torque before, and drives without a bit for it. */
  dead: string[];
  unknown: string[];
  /** Links of the safety circuit that only the description of the plant makes. */
  assumed: number;
  cut: boolean;
}

/** One step of a test, as the simulator takes it. */
export interface S7TrialStep {
  launch: boolean;
  set: Record<string, string>;
  /** Null lets a variable go. */
  force: Record<string, string | null>;
  runMs: number;
  expect: Record<string, string>;
}

/** What a test gave. */
export interface S7Outcome {
  passed: boolean;
  /** Whether everything that the start needs is there; null when that was no part of the test. */
  line_runs: boolean | null;
  /** Why it ended early. */
  error: string | null;
  steps: {
    step: number;
    atMs: number;
    passed: boolean;
    failed: { name: string; expected: string; actual: string }[];
    watch: Record<string, string>;
    notReady: { label: string; due: boolean; error: string | null; missing: S7Missing[] }[];
  }[];
  changes: { atMs: number; name: string; value: string }[];
  events: S7Event[];
}

/** What a recording takes, and when. */
export interface S7Order {
  names: string[];
  trigger: { name: string; rising: boolean; level: number } | null;
  every: number;
  before: number;
  after: number;
}

export interface S7Recording {
  phase: "waiting" | "recording" | "done" | "broken";
  names: string[];
  taken: number;
  triggerMs: number | null;
  /** Time and a value for each name; empty until nothing more is added. */
  samples: [ms: number, values: (number | null)[]][];
}
