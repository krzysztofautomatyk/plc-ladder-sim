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

export const DRIVE_STATES: Record<DriveState, string> = {
  inhibited: "blokada załączenia",
  readyToSwitchOn: "gotowy do załączenia",
  switchedOn: "załączony",
  running: "pracuje",
  stopping: "zatrzymuje się",
  fault: "usterka",
  dead: "bez zasilania",
};

/** Reads a description of a plant; says in words what is wrong with it. */
export function parsePlan(text: string): { plan: PlantPlan } | { error: string } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    return { error: `To nie jest poprawny plik JSON: ${e instanceof Error ? e.message : String(e)}` };
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return { error: "Opis instalacji musi być obiektem." };
  const plan = raw as Partial<PlantPlan>;
  for (const key of ["initial", "start", "links", "drives", "pulses", "tracks", "carriers", "controls", "ready", "sets"] as const) {
    const list: unknown = plan[key];
    if (list === undefined) continue;
    if (!Array.isArray(list)) return { error: `„${key}” musi być listą.` };
    if (list.some((one) => typeof one !== "object" || one === null || Array.isArray(one))) return { error: `W „${key}” każdy wpis musi być obiektem.` };
  }
  const names = (plan.tracks ?? []).map((t) => t.name);
  const twice = names.find((n, i) => names.indexOf(n) !== i);
  if (twice) return { error: `Dwa tory mają nazwę „${twice}”.` };
  for (const s of plan.sets ?? []) {
    const { id, values = [] } = s;
    if (typeof id !== "string" || !id || !Array.isArray(values) || values.some((v) => typeof v !== "object" || v === null || typeof v.to !== "string" || typeof v.value !== "string")) {
      return { error: "Zestaw zmiennych musi mieć id oraz listę „values” z „to” i „value”." };
    }
  }
  return { plan: { ...plan, name: plan.name ?? "Instalacja", spacing: plan.spacing ?? 1 } };
}

const PROBLEMS: Record<PlantProblem["kind"], string> = {
  missing: "nie ma tego w projekcie",
  value: "zła wartość",
  driven: "tę zmienną ustawia już powiązanie",
  twice: "wpisane dwa razy",
  word: "nieznane słowo",
};
export const problemText = (p: PlantProblem) => PROBLEMS[p.kind] ?? "nie pasuje";

export const ORIGINS: Record<Origin, string> = {
  "": "—",
  contact: "styk",
  plc: "inny sterownik",
  hmi: "panel HMI",
  safety: "program Safety",
  device: "urządzenie",
  parameter: "parametr",
};

export const count = (plan: PlantPlan) =>
  `${plan.drives?.length ?? 0} napędów, ${plan.tracks?.length ?? 0} torów, ${plan.carriers?.length ?? 0} wózków, ${plan.links?.length ?? 0} powiązań`;
