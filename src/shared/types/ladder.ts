/** The program as the editor and the backend have it. */

export type MemArea =
  | "coil"
  | "discrete"
  | "holding"
  | "input_reg"
  | "memory_bit"
  | "memory_word"
  /** Not memory: the index is the value itself, an operand of a box. */
  | "constant";
/** The PLC a project is written for. It decides the notation of the addresses. */
export type Controller = "plc_sim" | "siemens";
export type CmpOp = "eq" | "ne" | "gt" | "ge" | "lt" | "le";
export type MathOp = "add" | "sub" | "mul" | "div" | "mod" | "min" | "max" | "and" | "or" | "xor" | "shl" | "shr" | "rol" | "ror";
/** Boxes with three inputs, and MUX with a fourth. */
export type FnOp = "limit" | "sel" | "mux" | "norm_x" | "scale_x";
/** Number type of a box; a box without one works on plain words. */
export type NumType = "word" | "int" | "d_int" | "real";
export type DataType = "bool" | "word" | "int" | "d_int" | "u_int" | "real";

export interface Address {
  area: MemArea;
  index: number;
  /** Bit 0–15 inside a holding/input word (e.g. R1.3). */
  bit?: number | null;
  /** Upper word of a 32-bit constant; `index` is the lower one. */
  high?: number | null;
}

export type LadderElement =
  | { type: "contact_no"; id: string; address: Address }
  | { type: "contact_nc"; id: string; address: Address }
  | { type: "contact_rising"; id: string; address: Address }
  | { type: "contact_falling"; id: string; address: Address }
  | { type: "coil"; id: string; address: Address }
  | { type: "coil_negated"; id: string; address: Address }
  | { type: "coil_set"; id: string; address: Address }
  | { type: "coil_reset"; id: string; address: Address }
  | {
      type: "ton";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
    }
  | {
      type: "tof";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
    }
  | {
      type: "rto";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
      reset_address?: Address | null;
    }
  | {
      type: "tp";
      id: string;
      preset_ms: number;
      timer_index: number;
      done_address?: Address | null;
    }
  | {
      type: "ctu";
      id: string;
      preset: number;
      counter_index: number;
      done_address?: Address | null;
      reset_address?: Address | null;
    }
  | {
      type: "ctd";
      id: string;
      preset: number;
      counter_index: number;
      done_address?: Address | null;
      load_address?: Address | null;
    }
  | {
      /** The power counts up, `down_address` down. */
      type: "ctud";
      id: string;
      preset: number;
      counter_index: number;
      down_address?: Address | null;
      reset_address?: Address | null;
      load_address?: Address | null;
      /** QU: the count has reached the preset. */
      done_address?: Address | null;
      /** QD: the count is 0. */
      zero_address?: Address | null;
    }
  | {
      type: "math";
      id: string;
      op: MathOp;
      data_type?: NumType;
      a: Address;
      b: Address;
      dest: Address;
    }
  | { type: "move"; id: string; data_type?: NumType; source: Address; dest: Address }
  | { type: "convert"; id: string; from: NumType; to: NumType; source: Address; dest: Address }
  | { type: "compare"; id: string; op: CmpOp; data_type?: NumType; a: Address; b: Address }
  /** P_TRIG and N_TRIG: one scan when the power before it comes or goes. */
  | { type: "edge"; id: string; op: "p" | "n" }
  /** The power is one input, `other_address` the other one, which wins. */
  | { type: "bistable"; id: string; op: "sr" | "rs"; address: Address; other_address: Address }
  | {
      /**
       * LIMIT: a = MN, b = IN, c = MX. SEL: a = G, a bit, b = IN0, c = IN1. MUX: a = K, b = IN0, c = IN1, d = ELSE.
       * NORM_X and SCALE_X: a = MIN, b = VALUE, c = MAX.
       */
      type: "function";
      id: string;
      op: FnOp;
      data_type?: NumType;
      a: Address;
      b: Address;
      c: Address;
      d?: Address | null;
      dest: Address;
    }
  | { type: "wire"; id: string };

/** A parallel OR group placed inline within a rung's series (branches of contacts). */
export interface ParallelNode {
  type: "parallel";
  id: string;
  branches: LadderElement[][];
}

/** A node in a rung's series: a normal element or an inline parallel group. */
export type RungNode = LadderElement | ParallelNode;

export interface Rung {
  id: string;
  comment: string;
  elements: RungNode[];
  or_branches: LadderElement[][];
  enabled: boolean;
}

export interface LadderProgram {
  name: string;
  version: string;
  description: string;
  rungs: Rung[];
  metadata: Record<string, string>;
}

export type PaletteKind =
  | "contact_no"
  | "contact_nc"
  | "contact_rising"
  | "contact_falling"
  | "coil"
  | "coil_negated"
  | "coil_set"
  | "coil_reset"
  | "ton"
  | "tof"
  | "rto"
  | "tp"
  | "ctu"
  | "ctd"
  | "ctud"
  | "math"
  | "move"
  | "convert"
  | "compare"
  | "edge"
  | "bistable"
  | "function"
  | "wire"
  | "or_branch";
