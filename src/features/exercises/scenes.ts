/**
 * The machine of each exercise as parts of a drawing. An input can be pressed there, an output is seen moving.
 * Parts are named by what they are, so the drawing says in one look what the task means.
 */
import type { Exercise } from "./exercises.svelte";

export type Part =
  /** Inputs. */
  | "button"
  | "switch"
  | "sensor"
  /** Outputs. */
  | "motor"
  | "pump"
  | "fan"
  | "belt"
  | "valve"
  | "lamp"
  | "horn"
  | "cylinder"
  | "door"
  /** Numbers. */
  | "tank"
  | "gauge"
  | "number";

export type Level = 1 | 2 | 3;

interface Scene {
  level: Level;
  /** What does not follow from the kind of address: I is a switch, Q a lamp and R a number. */
  parts: Record<string, Part>;
}

const SCENES: Record<string, Scene> = {
  start_stop: { level: 1, parts: { I0: "button", I1: "button", Q0: "motor" } },
  motor_protection: { level: 1, parts: { I0: "button", I1: "button", Q0: "motor" } },
  stairs: { level: 1, parts: {} },
  reversing: { level: 1, parts: { I0: "button", I1: "button", I2: "button", Q0: "motor", Q1: "motor" } },
  delay: { level: 1, parts: { Q0: "belt" } },
  fan: { level: 1, parts: { Q0: "fan" } },
  conveyors: { level: 2, parts: { Q0: "belt", Q1: "belt" } },
  dose: { level: 1, parts: { I0: "button", Q0: "valve" } },
  debounce: { level: 2, parts: { I0: "sensor" } },
  toggle: { level: 2, parts: { I0: "button" } },
  two_pumps: { level: 2, parts: { Q0: "pump", Q1: "pump" } },
  doors: { level: 2, parts: { I0: "sensor", I1: "sensor", I2: "button", I3: "button", Q0: "door", Q1: "door" } },
  alarm: { level: 2, parts: { I0: "sensor", I1: "button", Q0: "horn" } },
  parking: { level: 2, parts: { I0: "sensor", I1: "sensor", I2: "button" } },
  packing: { level: 2, parts: { I0: "sensor", Q0: "cylinder" } },
  blink: { level: 2, parts: {} },
  star_delta: { level: 3, parts: { I0: "button", I1: "button", Q0: "motor" } },
  service: { level: 2, parts: { I1: "button" } },
  two_hands: { level: 3, parts: { I0: "button", I1: "button", Q0: "cylinder" } },
  traffic: { level: 3, parts: {} },
  sequence: { level: 3, parts: { I0: "button", I1: "sensor", I2: "sensor", I3: "sensor", Q0: "cylinder", Q1: "motor", Q2: "cylinder" } },
  tank: { level: 2, parts: { R0: "tank", Q0: "pump" } },
  sensor_break: { level: 2, parts: { R0: "gauge" } },
  recipe: { level: 3, parts: {} },
  peak: { level: 3, parts: { R0: "gauge", R1: "gauge", I0: "button" } },
  average: { level: 3, parts: { R0: "gauge", R1: "gauge", R2: "gauge" } },
  scaling: { level: 3, parts: { R0: "gauge", R10: "gauge" } },
};

export const levelOf = (exercise: Exercise): Level => SCENES[exercise.id]?.level ?? 1;

export interface Placed {
  address: string;
  name: string;
  part: Part;
  /** A lamp has its colour from the name: red, yellow, green. */
  color: string;
  /** On while nobody touches it. */
  rest: boolean;
  /** Written by the person and not by the program. */
  input: boolean;
}

const COLORS: [RegExp, string][] = [
  [/red|horn|fault|broken|alarm/i, "#da1e28"],
  [/yellow|amber|warn/i, "#f1c21b"],
  [/green|run|free/i, "#24a148"],
];

/** Every tag of the task that has a place on the drawing, inputs first. Markers have none. */
export function sceneOf(exercise: Exercise): Placed[] {
  const own = SCENES[exercise.id]?.parts ?? {};
  // A register that a step of the check writes is an input.
  const written = new Set(exercise.steps.flatMap((s) => Object.keys(s.set ?? {})));
  const parts = exercise.tags.flatMap((tag): Placed[] => {
    const area = tag.address[0];
    if (area === "M") return [];
    const input = area === "I" || written.has(tag.address);
    const part = own[tag.address] ?? (area === "I" ? "switch" : area === "Q" ? "lamp" : "number");
    const color = COLORS.find(([words]) => words.test(tag.name))?.[1] ?? "#f1c21b";
    return [{ address: tag.address, name: tag.name.replaceAll("_", " "), part, color, rest: tag.rest === 1, input }];
  });
  return [...parts.filter((p) => p.input), ...parts.filter((p) => !p.input)];
}

/** The top of a gauge: the largest number that the check uses, rounded up. */
export function topOf(exercise: Exercise, address: string): number {
  const numbers = exercise.steps.flatMap((s) => [
    Number((s.set as Record<string, number> | undefined)?.[address] ?? 0),
    ...s.expect.filter((e) => e.at === address).map((e) => e.to),
  ]);
  // The check also tries the largest number of a register, which would press all others together.
  const most = Math.max(1, ...numbers.filter((n) => n <= 32767));
  const step = 10 ** Math.floor(Math.log10(most));
  return [1, 2, 5, 10].map((n) => n * step).find((top) => top >= most)!;
}
