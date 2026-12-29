/** The machines around the simulated CPU, as `src-tauri/src/s7/plant.rs` reads and draws them. */

/** Where a signal comes from. */
export type Origin = "" | "contact" | "plc" | "hmi" | "safety" | "device" | "parameter";

export interface PlantInitial {
  to: string;
  value: string;
  label?: string;
  group?: string;
  origin?: Origin;
  /** Not proven by the program. */
  assumed?: boolean;
  note?: string;
}

export interface PlantPress {
  to: string;
  at: number;
  hold: number;
  label?: string;
  note?: string;
}

/** A signal that the user works with. */
export interface PlantControl {
  to: string;
  label?: string;
  group?: string;
  mode?: "switch" | "button" | "value" | "";
  /** A contact that opens. */
  inverted?: boolean;
  unit?: string;
  note?: string;
}

/** What has to be fulfilled so that the plant runs. */
export interface PlantReady {
  label: string;
  when: string;
  hint?: string;
  group?: string;
  /** 0: before the start, otherwise so many milliseconds after it. */
  withinMs?: number;
}

/** One value of a set, with the reason for it. */
export interface PlantSetValue {
  to: string;
  value: string;
  note?: string;
  origin?: Origin;
  assumed?: boolean;
}

/** Values that one button on the drawing writes, all of them or none; once and not held. */
export interface PlantSet {
  id: string;
  name?: string;
  note?: string;
  /** From an AI client or a file, and not approved by the user yet. */
  proposed?: boolean;
  values?: PlantSetValue[];
}

export interface PlantLink {
  to: string;
  label?: string;
  origin?: Origin;
  assumed?: boolean;
  when: string;
  /** Comes only with this one and stays while `when` holds. */
  start?: string;
  edge?: "" | "rise" | "fall";
  onMs?: number;
  offMs?: number;
  note?: string;
}

export interface PlantDrive {
  name: string;
  input: number;
  output: number;
  controlWord?: number;
  setpointWord?: number;
  actuals?: string[];
  reference?: number;
  highest?: number;
  lowest?: number;
  up?: number;
  down?: number;
  quick?: number;
  metresPerTurn?: number;
  released?: string;
  power?: string;
  safety?: { input: number; output: number } | null;
}

export interface PlantTrack {
  name: string;
  length: number;
  drive: string;
  speed?: number;
  stops?: { at: number; open: string }[];
  sensors?: { to: string; from: number; until: number; inverted?: boolean; kind?: string }[];
  exits?: { to: string; when?: string; kind?: string }[];
}

export interface PlantPlan {
  name: string;
  spacing: number;
  /** Values from the beginning, and buttons that start the plant. */
  initial?: PlantInitial[];
  start?: PlantPress[];
  controls?: PlantControl[];
  ready?: PlantReady[];
  links?: PlantLink[];
  drives?: PlantDrive[];
  pulses?: { to: string; drive: string; every: number }[];
  tracks?: PlantTrack[];
  carriers?: { name: string; track: string; at: number; kind?: string }[];
  sets?: PlantSet[];
}

export type DriveState = "inhibited" | "readyToSwitchOn" | "switchedOn" | "running" | "stopping" | "fault" | "dead";

export interface PlantPicture {
  /** In the order of the description; null: this one does not fit the program. */
  drives: ({ state: DriveState; speed: number; setpoint: number; metres: number; control: number; status: number } | null)[];
  carriers: ([track: number, at: number] | null)[];
  stops: boolean[][];
}

export interface PlantProblem {
  kind: "missing" | "value" | "driven" | "twice" | "word";
  place: string;
  text: string;
}
