/**
 * Unsaved form values of the Modbus TCP view. They live outside the component,
 * so that they are still there after a visit to another view.
 *
 * A sync replaces the draft only when the backend value differs from the one
 * seen last. Contents are compared, not objects: a refused server action makes
 * the store fetch a new, equal map, which must not undo unsaved edits.
 */
import { t } from "../../shared/i18n/index.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { unsaved } from "../../shared/stores/unsaved.svelte";
import { INPUT_REGISTERS } from "../../shared/ladder/elementFields";
import type {
  MappingType,
  MemArea,
  MemoryConfig,
  ModbusMapEntry,
  ModbusMapSnapshot,
  ModbusTable,
} from "../../shared/types";

export function defaultLength(t: MappingType): number {
  switch (t) {
    case "register_to_bit":
      return 16;
    case "bit_to_register":
      return 1;
    default:
      return 1;
  }
}

export const isBitArea = (a: MemArea) => a === "discrete" || a === "coil" || a === "memory_bit";
export const isBitTable = (t: ModbusTable) => t === "discrete" || t === "coil";

/** Areas and tables a rule may join; `validate_entry` in the backend refuses the rest. */
export function areaFits(type: MappingType, area: MemArea): boolean {
  return type === "direct" || isBitArea(area) === (type === "bit_to_register");
}

export function tableFits(e: Pick<ModbusMapEntry, "mapping_type" | "plc_area">, table: ModbusTable): boolean {
  const type = e.mapping_type ?? "direct";
  return isBitTable(table) === (type === "direct" ? isBitArea(e.plc_area) : type === "register_to_bit");
}

const AREA_LIMIT: Record<MemArea, keyof MemoryConfig | null> = {
  discrete: "inputs",
  coil: "outputs",
  memory_bit: "markers",
  holding: "data16",
  memory_word: "internal16",
  input_reg: null,
  constant: null,
};

/** Highest numbers a rule can have, so that its whole span exists on both sides. */
export function ruleMaxima(e: ModbusMapEntry, sizes: MemoryConfig) {
  const type = e.mapping_type ?? "direct";
  const key = AREA_LIMIT[e.plc_area];
  const size = key ? sizes[key] : INPUT_REGISTERS;
  const length = type === "direct" ? Math.max(1, e.length ?? 1) : 1;
  return {
    plcStart: Math.max(0, size - (type === "bit_to_register" ? 16 : length)),
    modbusStart: Math.max(0, 65536 - (type === "register_to_bit" ? 16 : length)),
    length: Math.max(1, Math.min(size - (e.plc_start ?? 0), 65536 - (e.modbus_start ?? 0))),
  };
}

/** The rule after a change of its type or area: tables and numbers that cannot stay are moved. */
export function fittingRule(e: ModbusMapEntry, sizes: MemoryConfig): ModbusMapEntry {
  const type = e.mapping_type ?? "direct";
  const next = { ...e };
  if (!areaFits(type, next.plc_area)) next.plc_area = type === "bit_to_register" ? "memory_bit" : "holding";
  if (!tableFits(next, next.modbus_table)) {
    next.modbus_table = isBitTable(next.modbus_table) ? "holding" : "coil";
  }
  next.plc_bit_offset = 0;
  if (type !== "direct") next.length = defaultLength(type);
  next.plc_start = Math.min(next.plc_start ?? 0, ruleMaxima({ ...next, length: 1 }, sizes).plcStart);
  next.modbus_start = Math.min(next.modbus_start ?? 0, ruleMaxima({ ...next, length: 1 }, sizes).modbusStart);
  if (type === "direct") next.length = Math.min(next.length ?? 1, ruleMaxima(next, sizes).length);
  return next;
}

/** Registers of the timers and counters, as in `plc/memory/layout.rs`. */
const BLOCK_BANK = { from: 2048, to: 3584 };

/** What clients can never write, whatever the rule says; the backend decides the same. */
export function onlyRead(e: ModbusMapEntry): boolean {
  if (e.modbus_table === "discrete" || e.modbus_table === "input_reg") return true;
  if (e.plc_area === "discrete" || e.plc_area === "input_reg") return true;
  const first = e.plc_start ?? 0;
  const last = first + ((e.mapping_type ?? "direct") === "direct" ? Math.max(1, e.length ?? 1) - 1 : 0);
  return e.plc_area === "holding" && first >= BLOCK_BANK.from && last < BLOCK_BANK.to;
}

export function normalizeEntry(e: ModbusMapEntry): ModbusMapEntry {
  return {
    id: e.id,
    enabled: e.enabled,
    mapping_type: e.mapping_type ?? "direct",
    symbol_name: e.symbol_name ?? "",
    plc_area: e.plc_area,
    plc_start: e.plc_start ?? 0,
    plc_bit_offset: e.plc_bit_offset ?? 0,
    modbus_table: e.modbus_table,
    modbus_start: e.modbus_start ?? 0,
    length: e.length ?? defaultLength(e.mapping_type ?? "direct"),
    is_write_protected: (e.is_write_protected ?? false) || onlyRead(e),
    comment: e.comment ?? "",
  };
}

/** The map as the form holds it. */
function formValues(map: ModbusMapSnapshot) {
  return {
    identity: map.identity_fallback,
    entries: map.entries.map((e) => normalizeEntry(e)),
  };
}

export class ModbusDraft {
  port = $state<number | null>(5020);
  identity = $state(true);
  entries = $state<ModbusMapEntry[]>([]);

  private seenPort: number | null = null;
  private seenMap: string | null = null;

  // No sync or load method may read a $state field: the calling effect would depend on the draft and undo edits.
  syncPort(port: number) {
    if (port !== this.seenPort) this.loadPort(port);
  }

  syncMap(map: ModbusMapSnapshot) {
    if (JSON.stringify(formValues(map)) !== this.seenMap) this.loadMap(map);
  }

  loadPort(port: number) {
    this.seenPort = port;
    this.port = port;
  }

  /** The map is saved as one unit, so its two parts load together. */
  loadMap(map: ModbusMapSnapshot) {
    const values = formValues(map);
    this.seenMap = JSON.stringify(values);
    this.identity = values.identity;
    this.entries = values.entries;
  }

  /** True when Save map would send something else than the backend holds. */
  isMapDirty(map: ModbusMapSnapshot): boolean {
    return this.mapContent() !== JSON.stringify(formValues(map));
  }

  /**
   * True when the form differs from the map loaded last. For the question before
   * a loss: a view never opened, or a map replaced while the view is closed,
   * would look changed to `isMapDirty`.
   */
  hasMapEdits(): boolean {
    // The form is read first: an early return on `seenMap` would cut the dependency on it.
    const current = this.mapContent();
    return this.seenMap !== null && current !== this.seenMap;
  }

  private mapContent(): string {
    return JSON.stringify(
      formValues({
        identity_fallback: this.identity,
        entries: this.entries,
      })
    );
  }
}

/** The draft of the view; one for the whole session of the app. */
export const modbusDraft = new ModbusDraft();

unsaved.register("modbusMap", {
  get label() { return t("Mapa Modbus (niezapisana)"); },
  isDirty: () => modbusDraft.hasMapEdits(),
  reload: () => modbusDraft.loadMap(plc.modbusMap),
});
