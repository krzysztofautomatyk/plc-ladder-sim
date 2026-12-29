/** The Modbus server and its map. */
import type { MemArea } from "./ladder";

export type ModbusTable = "coil" | "discrete" | "holding" | "input_reg";
/** How a Modbus matrix rule translates PLC ↔ Modbus. */
export type MappingType = "direct" | "bit_to_register" | "register_to_bit";
/** Per-rule write-protect deny behaviour (global SCADA write enable still required). */
export type WriteProtectMode = "strict" | "silent_drop";

export interface ModbusStatus {
  enabled: boolean;
  running: boolean;
  port: number;
  bind: string;
  write_enabled: boolean;
  last_error: string;
}

export interface ModbusMapEntry {
  id: string;
  enabled: boolean;
  /** Default: direct (1:1). */
  mapping_type?: MappingType;
  symbol_name: string;
  plc_area: MemArea;
  /** PLC start index (serde alias of legacy plc_index). */
  plc_start: number;
  /** Bit offset 0–15 inside a word (RegisterToBit). */
  plc_bit_offset?: number;
  modbus_table: ModbusTable;
  /** First Modbus address (serde alias of legacy modbus_address). */
  modbus_start: number;
  /** Span on Modbus side (Direct ≥1; BitToRegister 1; RegisterToBit 16). */
  length?: number;
  /** When true, Modbus writes targeting this rule are denied. */
  is_write_protected?: boolean;
  comment: string;
}

export interface ModbusMapSnapshot {
  entries: ModbusMapEntry[];
  identity_fallback: boolean;
  /** Strict exception vs silent ACK when a rule is write-protected. */
  write_protect_mode?: WriteProtectMode;
}
