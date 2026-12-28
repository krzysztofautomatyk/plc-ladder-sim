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
}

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
