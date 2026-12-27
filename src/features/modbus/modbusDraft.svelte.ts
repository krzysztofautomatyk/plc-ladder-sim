/**
 * Unsaved form values of the Modbus TCP view. They live outside the component,
 * so that they are still there after a visit to another view.
 *
 * A sync replaces the draft only when the backend value differs from the one
 * seen last. Contents are compared, not objects: a refused server action makes
 * the store fetch a new, equal map, which must not undo unsaved edits.
 */
import { plc } from "../../shared/stores/plc.svelte";
import { unsaved } from "../../shared/stores/unsaved.svelte";
import type {
  MappingType,
  ModbusMapEntry,
  ModbusMapSnapshot,
  WriteProtectMode,
} from "../../shared/lib/types";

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
    is_write_protected: e.is_write_protected ?? false,
    comment: e.comment ?? "",
  };
}

/** The map as the form holds it. */
function formValues(map: ModbusMapSnapshot) {
  return {
    identity: map.identity_fallback,
    writeMode: map.write_protect_mode ?? "strict",
    entries: map.entries.map((e) => normalizeEntry(e)),
  };
}

export class ModbusDraft {
  port = $state<number | null>(5020);
  identity = $state(true);
  writeMode = $state<WriteProtectMode>("strict");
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

  /** The map is saved as one unit, so its three parts load together. */
  loadMap(map: ModbusMapSnapshot) {
    const values = formValues(map);
    this.seenMap = JSON.stringify(values);
    this.identity = values.identity;
    this.writeMode = values.writeMode;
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
        write_protect_mode: this.writeMode,
        entries: this.entries,
      })
    );
  }
}

/** The draft of the view; one for the whole session of the app. */
export const modbusDraft = new ModbusDraft();

unsaved.register("modbusMap", {
  label: "Mapa Modbus (niezapisana)",
  isDirty: () => modbusDraft.hasMapEdits(),
  reload: () => modbusDraft.loadMap(plc.modbusMap),
});
