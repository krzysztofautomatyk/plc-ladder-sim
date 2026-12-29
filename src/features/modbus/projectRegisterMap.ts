/**
 * Live register map and JSON export for the active project's saved Modbus map.
 *
 * Water Tank keeps its hand-written operator table (with reserved HR 122…150),
 * while every other project is described by the rules in `plc.modbusMap`.
 */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import { formatAddress, isSiemens } from "../../shared/ladder/address/addressFormat";
import type {
  MemArea,
  MemorySnapshot,
  ModbusMapSnapshot,
  ModbusTable,
  PlcSymbol,
} from "../../shared/types";
import type { RegisterAccess } from "../../shared/samples/waterTankModbusMap";
import { reference } from "./registerTable";

type BitArea = "discrete" | "coil" | "memory_bit";
type WordArea = "holding" | "input_reg" | "memory_word";

export type RegisterLive =
  | { kind: "holding"; plcR: number }
  | { kind: "pack_i"; start: number }
  | { kind: "pack_q"; start: number }
  | { kind: "pack_m"; start: number }
  | { kind: "word"; area: WordArea; index: number }
  | { kind: "bit"; area: BitArea; index: number }
  | { kind: "word_bit"; area: WordArea; index: number; bit: number }
  | { kind: "reserved" };

export interface ProjectRegisterBit {
  bit: number;
  tag: string;
  meaning: string;
}

export interface ProjectRegisterRow {
  key: string;
  hr: number;
  table: ModbusTable;
  reference: string;
  tableLabel: string;
  symbol: string;
  plc: string;
  access: RegisterAccess;
  dataType: string;
  description: string;
  live: RegisterLive;
  bits?: ProjectRegisterBit[];
  /** Direct holding register address that the view may force in-app. */
  forceHolding?: number;
}

export const REGISTER_TABLE_LONG = perLanguage((): Record<ModbusTable, string> => ({
  coil: t("0x Coils (FC01/FC05/FC15)"),
  discrete: t("1x Discrete Inputs (FC02)"),
  input_reg: t("3x Input Registers (FC04)"),
  holding: t("4x Holding Registers (FC03/FC06/FC16)"),
}));

const TABLE_ORDER: ModbusTable[] = ["coil", "discrete", "input_reg", "holding"];
const AREA_PREFIX: Record<MemArea, string> = {
  discrete: "I",
  coil: "Q",
  memory_bit: "M",
  holding: "R",
  memory_word: "MR",
  input_reg: "IW",
  constant: "",
};

function addressLabel(area: MemArea, index: number): string {
  return isSiemens() ? formatAddress({ area, index }) : `${AREA_PREFIX[area]}${index}`;
}

function isBitArea(area: MemArea): area is BitArea {
  return area === "discrete" || area === "coil" || area === "memory_bit";
}

function isWordArea(area: MemArea): area is WordArea {
  return area === "holding" || area === "input_reg" || area === "memory_word";
}

/** Stable comparison key so the Water Tank table is used only for its own map. */
export function modbusMapSignature(map: ModbusMapSnapshot): string {
  return JSON.stringify({
    identity_fallback: map.identity_fallback,
    write_protect_mode: map.write_protect_mode ?? "strict",
    entries: map.entries.map((e) => ({
      id: e.id,
      enabled: e.enabled,
      mapping_type: e.mapping_type ?? "direct",
      symbol_name: e.symbol_name ?? "",
      plc_area: e.plc_area,
      plc_start: e.plc_start,
      plc_bit_offset: e.plc_bit_offset ?? 0,
      modbus_table: e.modbus_table,
      modbus_start: e.modbus_start,
      length: e.length ?? 1,
      is_write_protected: !!e.is_write_protected,
      comment: e.comment ?? "",
    })),
  });
}

/** One row per address reached by an enabled rule of the saved project map. */
export function buildProjectRegisterRows(
  map: ModbusMapSnapshot,
  tags: PlcSymbol[],
): ProjectRegisterRow[] {
  const byAddress = new Map<string, PlcSymbol>();
  for (const tag of tags) byAddress.set(`${tag.area}:${tag.index}`, tag);
  const rows: ProjectRegisterRow[] = [];

  for (const e of map.entries) {
    if (!e.enabled) continue;
    const type = e.mapping_type ?? "direct";
    const writable = !e.is_write_protected;
    const access: RegisterAccess = writable ? "R/W" : "R";
    const tableLabel = REGISTER_TABLE_LONG()[e.modbus_table];

    if (type === "bit_to_register") {
      const area = e.plc_area;
      if (!isBitArea(area)) continue;
      const bits: ProjectRegisterBit[] = [];
      for (let bit = 0; bit < 16; bit++) {
        const index = e.plc_start + bit;
        const tag = byAddress.get(`${area}:${index}`);
        bits.push({
          bit,
          tag: addressLabel(area, index),
          meaning: tag
            ? `${tag.name}${tag.comment ? ` — ${tag.comment}` : ""}`
            : t("— rezerwa"),
        });
      }
      const first = byAddress.get(`${area}:${e.plc_start}`);
      const symbol = e.symbol_name || first?.name || addressLabel(area, e.plc_start);
      const live: RegisterLive =
        area === "discrete"
          ? { kind: "pack_i", start: e.plc_start }
          : area === "coil"
            ? { kind: "pack_q", start: e.plc_start }
            : { kind: "pack_m", start: e.plc_start };
      const dataType =
        area === "discrete"
          ? t("WORD (16-bit packed discrete inputs)")
          : area === "coil"
            ? t("WORD (16-bit packed coils)")
            : t("WORD (16-bit packed memory bits)");
      rows.push({
        key: `${e.modbus_table}:${e.modbus_start}`,
        hr: e.modbus_start,
        table: e.modbus_table,
        reference: reference(e.modbus_table, e.modbus_start),
        tableLabel,
        symbol,
        plc: `${addressLabel(area, e.plc_start)}…${addressLabel(area, e.plc_start + 15)}`,
        access,
        dataType,
        description: e.comment || symbol,
        live,
        bits,
      });
      continue;
    }

    if (type === "register_to_bit") {
      const area = e.plc_area;
      if (!isWordArea(area)) continue;
      const baseBit = e.plc_bit_offset ?? 0;
      const wordTag = byAddress.get(`${area}:${e.plc_start}`);
      const symbol = wordTag?.name || e.symbol_name || addressLabel(area, e.plc_start);
      for (let i = 0; i < 16; i++) {
        const bit = baseBit + i;
        if (bit > 15) break;
        const address = e.modbus_start + i;
        rows.push({
          key: `${e.modbus_table}:${address}`,
          hr: address,
          table: e.modbus_table,
          reference: reference(e.modbus_table, address),
          tableLabel,
          symbol,
          plc: `${addressLabel(area, e.plc_start)}.${bit}`,
          access,
          dataType: t("BOOL (bit from 16-bit register)"),
          description: e.comment || symbol,
          live: { kind: "word_bit", area, index: e.plc_start, bit },
        });
      }
      continue;
    }

    const length = e.length ?? 1;
    for (let i = 0; i < length; i++) {
      const area = e.plc_area;
      const plcIndex = e.plc_start + i;
      const address = e.modbus_start + i;
      const tag = byAddress.get(`${area}:${plcIndex}`);
      const symbol = tag?.name || e.symbol_name || addressLabel(area, plcIndex);
      const live: RegisterLive =
        area === "holding"
          ? { kind: "holding", plcR: plcIndex }
          : area === "input_reg" || area === "memory_word"
            ? { kind: "word", area, index: plcIndex }
            : isBitArea(area)
              ? { kind: "bit", area, index: plcIndex }
              : { kind: "reserved" };
      const dataType =
        area === "holding"
          ? t("INT (16-bit holding register)")
          : isWordArea(area)
            ? t("WORD (16-bit register)")
            : "BOOL";
      rows.push({
        key: `${e.modbus_table}:${address}`,
        hr: address,
        table: e.modbus_table,
        reference: reference(e.modbus_table, address),
        tableLabel,
        symbol,
        plc: addressLabel(area, plcIndex),
        access,
        dataType,
        description: tag?.comment || e.comment || symbol,
        live,
        ...(writable && area === "holding" ? { forceHolding: plcIndex } : {}),
      });
    }
  }

  return rows.sort(
    (a, b) => TABLE_ORDER.indexOf(a.table) - TABLE_ORDER.indexOf(b.table) || a.hr - b.hr,
  );
}

function packBits(getBit: (index: number) => boolean, start: number): number {
  let word = 0;
  for (let bit = 0; bit < 16; bit++) {
    if (getBit(start + bit)) word |= 1 << bit;
  }
  return word & 0xffff;
}

function wordAt(memory: MemorySnapshot, area: WordArea, index: number): number {
  if (area === "holding") return memory.holding_registers[index] ?? 0;
  if (area === "input_reg") return memory.input_registers[index] ?? 0;
  return memory.memory_words[index] ?? 0;
}

export function registerLiveValue(live: RegisterLive, memory: MemorySnapshot): number | null {
  switch (live.kind) {
    case "holding":
      return memory.holding_registers[live.plcR] ?? 0;
    case "word":
      return wordAt(memory, live.area, live.index);
    case "bit":
      if (live.area === "discrete") return memory.discrete_inputs[live.index] ? 1 : 0;
      if (live.area === "coil") return memory.coils[live.index] ? 1 : 0;
      return memory.memory_bits?.[live.index] ? 1 : 0;
    case "pack_i":
      return packBits((i) => Boolean(memory.discrete_inputs[i]), live.start);
    case "pack_q":
      return packBits((i) => Boolean(memory.coils[i]), live.start);
    case "pack_m":
      return packBits((i) => Boolean(memory.memory_bits?.[i]), live.start);
    case "word_bit":
      return (wordAt(memory, live.area, live.index) >> live.bit) & 1;
    case "reserved":
      return null;
  }
}

export interface ProjectRegisterMapExportItem {
  modbus_hr: number;
  modbus_table: string;
  symbol: string;
  plc_location: string;
  access: RegisterAccess;
  data_type: string;
  description: string;
  live_value?: number | null;
  live_hex?: string | null;
  bits?: {
    bit: number;
    tag: string;
    meaning: string;
    state?: number | null;
  }[];
}

export interface ProjectRegisterMapExportConfig {
  title: string;
  device: string;
  protocol: string;
  port: number;
  exported_at: string;
  total_registers: number;
  registers: ProjectRegisterMapExportItem[];
}

function rangeLabel(rows: ProjectRegisterRow[]): string {
  if (!rows.length) return "";
  const table = rows[0].table;
  if (rows.some((r) => r.table !== table)) return "";
  const prefix =
    table === "holding"
      ? "HR"
      : table === "coil"
        ? "Coil"
        : table === "discrete"
          ? "DI"
          : "IR";
  const min = Math.min(...rows.map((r) => r.hr));
  const max = Math.max(...rows.map((r) => r.hr));
  return min === max ? `${prefix} ${min}` : `${prefix} ${min}–${max}`;
}

export function exportProjectRegisterMapJson(
  rows: ProjectRegisterRow[],
  device: string,
  liveValueGetter?: (row: ProjectRegisterRow) => number | null,
  port = 5020,
): string {
  const registers: ProjectRegisterMapExportItem[] = rows.map((row) => {
    const val = liveValueGetter ? liveValueGetter(row) : null;
    const hex =
      val != null ? "0x" + (val & 0xffff).toString(16).toUpperCase().padStart(4, "0") : null;
    const item: ProjectRegisterMapExportItem = {
      modbus_hr: row.hr,
      modbus_table: row.tableLabel,
      symbol: row.symbol,
      plc_location: row.plc,
      access: row.access,
      data_type: row.dataType,
      description: row.description,
    };
    if (val != null) {
      item.live_value = val;
      item.live_hex = hex;
    }
    if (row.bits?.length) {
      item.bits = row.bits.map((b) => {
        const state = val != null ? (val >> b.bit) & 1 : null;
        return {
          bit: b.bit,
          tag: b.tag,
          meaning: b.meaning,
          ...(state != null ? { state } : {}),
        };
      });
    }
    return item;
  });

  const range = rangeLabel(rows);
  const config: ProjectRegisterMapExportConfig = {
    title: t("{0} Modbus Register Map{1}", device, range ? ` (${range})` : ""),
    device,
    protocol: "Modbus TCP",
    port,
    exported_at: new Date().toISOString(),
    total_registers: registers.length,
    registers,
  };
  return JSON.stringify(config, null, 2);
}
