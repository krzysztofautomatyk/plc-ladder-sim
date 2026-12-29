/** The running simulation: state, memory, forces, trace and logs. */
import type { MemArea, NumType } from "./ladder";

export type PlcRunState = "stop" | "run" | "fault";

export interface MemorySnapshot {
  coils: boolean[];
  discrete_inputs: boolean[];
  holding_registers: number[];
  input_registers: number[];
  memory_bits: boolean[];
  memory_words: number[];
  /** Timer ET (ms) by instance — always full bank in live snapshots. */
  timer_et?: number[];
  /** Timer done Q by instance. */
  timer_q?: boolean[];
  /** Counter CV by instance. */
  counter_cv?: number[];
  /** Counter done Q by instance. */
  counter_q?: boolean[];
  run_state: PlcRunState;
  scan_count: number;
  last_scan_us: number;
  cycle_ms: number;
  program_hash: string;
  program_version: string;
  fault_code: number;
  fault_message: string;
}

/** One active process-image force (overrides reads until released). */
export interface ForceRecord {
  area: MemArea;
  index: number;
  /** Bit 0–15 inside a word area; absent for whole words and bit areas. */
  bit?: number | null;
  value: number;
}

/** A signal of the time chart. */
export interface TracePoint {
  area: MemArea;
  index: number;
  bit: number | null;
}

/** Samples of the time chart, one of every scan. */
export interface TraceRead {
  /** Changes with every choice of signals. */
  id: number;
  next: number;
  more: boolean;
  ms: number[];
  /** Positions in `ms` before which the PLC did not run. */
  starts: number[];
  values: (number | null)[][];
}

export interface SimStatus {
  running: boolean;
  run_state: PlcRunState;
  cycle_ms: number;
  scan_count: number;
  last_scan_us: number;
  program_hash: string;
  program_version: string;
  modbus_port: number;
  modbus_enabled: boolean;
  modbus_running: boolean;
  modbus_error: string;
  fault_code: number;
  fault_message: string;
}

export interface ProgramInfo {
  name: string;
  version: string;
  hash: string;
  instruction_count: number;
}

export interface ScanTickEvent {
  scan_count: number;
  last_scan_us: number;
  cycle_ms: number;
  run_state: PlcRunState;
  active_elements: string[];
  active_rungs: string[];
  fault_code: number;
  fault_message: string;
}

export interface LogEntry {
  seq: number;
  ts: string;
  level: string;
  target: string;
  message: string;
  fields: string;
}

export interface MemoryConfig {
  inputs: number;
  outputs: number;
  markers: number;
  data16: number;
  data32: number;
  internal16: number;
  timers: number;
  counters: number;
}

export interface MemoryConfigInfo {
  config: MemoryConfig;
  limits: MemoryConfig;
  register_pool: number;
}

/** One move of the script that checks an exercise; mirrors `src-tauri/src/plc/exercise.rs`. */
export interface ExerciseStep {
  set?: Record<string, number>;
  run_ms: number;
  expect: { at: string; type?: NumType; from: number; to: number }[];
  /** It has to be so in every scan of the step. */
  always?: boolean;
}

export interface ExerciseVerdict {
  passed: boolean;
  /** The step that failed, or the number of steps. */
  step: number;
  at_ms: number;
  at: string;
  value: number;
  fault: string;
}
