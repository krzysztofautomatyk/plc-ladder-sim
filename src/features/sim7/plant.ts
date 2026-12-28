/** The machines around the simulated CPU, as `src-tauri/src/s7/plant.rs` reads and draws them. */

export interface PlantLink {
  to: string;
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
  initial?: { to: string; value: string; note?: string }[];
  start?: { to: string; at: number; hold: number; note?: string }[];
  links?: PlantLink[];
  drives?: PlantDrive[];
  pulses?: { to: string; drive: string; every: number }[];
  tracks?: PlantTrack[];
  carriers?: { name: string; track: string; at: number; kind?: string }[];
}

export type DriveState = "inhibited" | "readyToSwitchOn" | "switchedOn" | "running" | "stopping" | "fault" | "dead";

export interface PlantPicture {
  drives: { state: DriveState; speed: number; setpoint: number; metres: number; control: number; status: number }[];
  carriers: [track: number, at: number][];
  stops: boolean[][];
}

export interface PlantProblem {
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
  for (const key of ["initial", "start", "links", "drives", "pulses", "tracks", "carriers"] as const) {
    if (plan[key] !== undefined && !Array.isArray(plan[key])) return { error: `„${key}” musi być listą.` };
  }
  const names = (plan.tracks ?? []).map((t) => t.name);
  const twice = names.find((n, i) => names.indexOf(n) !== i);
  if (twice) return { error: `Dwa tory mają nazwę „${twice}”.` };
  return { plan: { ...plan, name: plan.name ?? "Instalacja", spacing: plan.spacing ?? 1 } };
}

export const count = (plan: PlantPlan) =>
  `${plan.drives?.length ?? 0} napędów, ${plan.tracks?.length ?? 0} torów, ${plan.carriers?.length ?? 0} wózków, ${plan.links?.length ?? 0} powiązań`;
