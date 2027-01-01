/** Constants and small functions that the layers of the store share. */
import { t } from "../../i18n/index.svelte";
import type {
  LadderProgram,
  MemorySnapshot,
  PlcProgramUnit,
  Rung,
  Seed,
  SimStatus,
} from "../../types";
import { WATER_TANK_MEMORY_SEED } from "../../samples/waterTankProgram";
import { SvelteSet } from "svelte/reactivity";

export function emptyMemory(): MemorySnapshot {
  // Match backend COMPACT_* sizes (R0…R255 for live MOVE/math/cmp on water-tank).
  return {
    coils: Array(256).fill(false),
    discrete_inputs: Array(256).fill(false),
    holding_registers: Array(256).fill(0),
    input_registers: Array(32).fill(0),
    memory_bits: Array(256).fill(false),
    memory_words: Array(256).fill(0),
    timer_et: Array(256).fill(0),
    timer_q: Array(256).fill(false),
    counter_cv: Array(256).fill(0),
    counter_q: Array(256).fill(false),
    run_state: "stop",
    scan_count: 0,
    last_scan_us: 0,
    cycle_ms: 20,
    program_hash: "",
    program_version: "",
    fault_code: 0,
    fault_message: "",
  };
}

/** The engine fields that command replies, scan events and memory images share. */
export type EngineState = Pick<
  SimStatus,
  "run_state" | "scan_count" | "last_scan_us" | "cycle_ms" | "fault_code" | "fault_message"
>;

/** The scan runtime could not be built. Other fault codes come from a scan. */
export const RUNTIME_FAULT_CODE = 100;

/** Section for signals that were added from the diagram. */
export const WATCH_FROM_LADDER = "Z drabinki";

/** How often the process image is read while the engine does not run. */
export const IDLE_REFRESH_MS = 500;

/** How often the state of the audit log file is asked for. */
export const AUDIT_REFRESH_MS = 1000;

/** How often the window asks about the Modbus server. */
export const MODBUS_REFRESH_MS = 1000;

/** One text for a fault, whether a command reply or an event reported it. */
export function faultText(code: number, message: string): string {
  const next =
    code === RUNTIME_FAULT_CODE
      ? t("press RUN again or restart the app.")
      : t("fix the cause and press RUN.");
  // Codes of `ScanError`; the rest has only the words of the backend.
  const why = code === 2 ? t("arithmetic overflow") : code === 3 ? t("divide by zero") : message;
  return t("FAULT {0}: {1}. Outputs Q cleared: {2}", code, why, next);
}

export function errorDetail(error: string | null | undefined): string {
  return error ? ` (${error})` : "";
}

export function ensureOr(r: Rung): Rung {
  return { ...r, or_branches: r.or_branches ?? [] };
}

/** Replace the contents of a reactive set in place (keeps the same instance). */
export function syncSet(target: SvelteSet<string>, values: string[]): void {
  target.clear();
  for (const v of values) target.add(v);
}

export function withScene(metadata: Record<string, string> | undefined, texts: string[], keys = SCENE): Record<string, string> {
  const rest = Object.fromEntries(Object.entries(metadata ?? {}).filter(([key]) => !keys.includes(key)));
  keys.forEach((key, i) => {
    if (texts[i]) rest[key] = texts[i];
  });
  return rest;
}

export function waterTankSeeds(): Seed[] {
  const seeds: Seed[] = [];
  for (const [index, value] of Object.entries(WATER_TANK_MEMORY_SEED.holdings)) {
    seeds.push({ area: "holding", index: Number(index), value });
  }
  for (const [index, value] of Object.entries(WATER_TANK_MEMORY_SEED.discretes)) {
    seeds.push({ area: "discrete", index: Number(index), value: value ? 1 : 0 });
  }
  return seeds;
}

export function normalizeProgram(p: LadderProgram): LadderProgram {
  return {
    ...p,
    rungs: (p.rungs ?? []).map((r) => ({
      ...r,
      or_branches: r.or_branches ?? [],
      elements: r.elements ?? [],
      enabled: r.enabled !== false,
    })),
    metadata: p.metadata ?? {},
  };
}

/**
 * Equal text for equal programs: keys are sorted, and `null` reads like a
 * missing key, which is how Rust writes an empty field.
 */
export function programContent(program: LadderProgram): string {
  return JSON.stringify(normalizeProgram(program), (_key, value: unknown) => {
    if (!value || typeof value !== "object" || Array.isArray(value)) return value;
    const fields = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(fields)
        .sort()
        .filter((key) => fields[key] != null)
        .map((key) => [key, fields[key]])
    );
  });
}

/** What the scan depends on: no comments, labels or names. */
export function programsLogic(units: PlcProgramUnit[]): string {
  return JSON.stringify(
    units.map(({ id, calls, program }) => [
      id,
      calls,
      program.rungs.map((r) => [r.id, r.enabled !== false, r.or_branches ?? [], r.elements]),
    ]),
  );
}

export const COIL_TYPES = new Set(["coil", "coil_negated", "coil_set", "coil_reset"]);

export function isCoilKind(kind: string): boolean {
  return COIL_TYPES.has(kind);
}

/** The plant around the simulated CPU and its visualization, in the metadata of the main program. */
export const SCENE = ["s7:plant", "s7:hmi"];
/** What has a history of its own: undo of the ladder leaves it as it is: also the name of the imported project, how its values are shown, what is watched and its tests. */
export const APART = [...SCENE, "tia:mirror", "tia:formats", "s7:watch", "s7:trials", "s7:record"];
