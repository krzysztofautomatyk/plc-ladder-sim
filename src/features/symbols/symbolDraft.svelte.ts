/**
 * Unsaved rows of the PLC tags view. They live outside the component, so that
 * they are still there after a visit to another view. Same rules as the Modbus
 * draft: a sync replaces the rows only when the backend content differs from
 * the one seen last.
 */
import { t } from "../../shared/i18n/index.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { unsaved } from "../../shared/stores/unsaved.svelte";
import { formatAddress, isSiemens } from "../../shared/ladder/address/addressFormat";
import { INPUT_REGISTERS } from "../../shared/ladder/elementFields";
import type { MemArea, MemoryConfig, PlcSymbol } from "../../shared/types";

export function displayFor(area: MemArea, index: number) {
  return formatAddress({ area, index });
}

/** Highest address a tag can have. R goes on above the user data: the timer and counter banks. */
export function lastIndex(area: MemArea, memory: MemoryConfig): number {
  const size = {
    discrete: memory.inputs,
    coil: memory.outputs,
    memory_bit: memory.markers,
    memory_word: memory.internal16,
    input_reg: INPUT_REGISTERS,
    holding: 4096,
    constant: 1,
  }[area];
  return Math.max(0, size - 1);
}

/** The rows as Save table sends them, with a fixed key order. */
function cleaned(rows: PlcSymbol[]): PlcSymbol[] {
  return rows.map((r) => ({
    id: r.id,
    name: r.name.trim() || "Unnamed",
    area: r.area,
    index: r.index,
    data_type: r.data_type,
    comment: r.comment,
    address_display: r.name.includes(".") && isSiemens() ? r.name.trim() : displayFor(r.area, r.index),
    ...(r.siemens ? { siemens: r.siemens } : {}),
  }));
}

const content = (rows: PlcSymbol[]) => JSON.stringify(cleaned(rows));

export class SymbolDraft {
  rows = $state<PlcSymbol[]>([]);

  private seen: string | null = null;

  // No sync or load method may read a $state field: the calling effect would depend on the draft and undo edits.
  sync(symbols: PlcSymbol[]) {
    if (content(symbols) !== this.seen) this.load(symbols);
  }

  load(symbols: PlcSymbol[]) {
    this.seen = content(symbols);
    this.rows = symbols.map((s) => ({ ...s }));
  }

  toSave(): PlcSymbol[] {
    return cleaned(this.rows);
  }

  /** True when Save table would send something else than was loaded. */
  isDirty(): boolean {
    // The rows are read first: an early return on `seen` would cut the dependency on them.
    const current = content(this.rows);
    return this.seen !== null && current !== this.seen;
  }

  /** Saves the rows; after a refusal they stay as the user left them. */
  async save(): Promise<string | null> {
    const error = await plc.saveSymbols(this.toSave());
    // Load here too: the backend may answer with the content seen last.
    if (error === null) this.load(plc.symbols);
    return error;
  }

  /** Changes the saved tags at once. Rows that wait for Save table keep waiting. */
  private async change(edit: (rows: PlcSymbol[]) => PlcSymbol[]): Promise<string | null> {
    const all = edit($state.snapshot(plc.symbols) as PlcSymbol[]);
    const { seen, rows } = this;
    const waiting = this.isDirty();
    if (waiting) {
      // Before the call: the view syncs as soon as the store has the new tags.
      this.seen = content(all);
      this.rows = edit(rows);
    }
    const error = await plc.saveSymbols(cleaned(all));
    if (error !== null && waiting) {
      this.seen = seen;
      this.rows = rows;
    }
    return error;
  }

  /** For the tables of a project for Siemens, which save every change at once. */
  edit(change: (rows: PlcSymbol[]) => PlcSymbol[]): Promise<string | null> {
    return this.change(change);
  }

  addTags(tags: PlcSymbol[]): Promise<string | null> {
    return this.change((rows) => [...rows, ...tags]);
  }

  moveTag(id: string, area: MemArea, index: number): Promise<string | null> {
    return this.change((rows) =>
      rows.map((r) => (r.id === id ? { ...r, area, index, address_display: displayFor(area, index) } : r)),
    );
  }
}

/** The draft of the view; one for the whole session of the app. */
export const symbolDraft = new SymbolDraft();

unsaved.register("tags", {
  get label() { return t("Tagi PLC (niezapisane)"); },
  isDirty: () => symbolDraft.isDirty(),
  reload: () => symbolDraft.load(plc.symbols),
});
