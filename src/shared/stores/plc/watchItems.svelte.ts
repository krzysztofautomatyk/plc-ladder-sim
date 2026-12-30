/** Rows and colours of the watch tables. */
import { t } from "../../i18n/index.svelte";
import { formatAddress, parseVarString } from "../../ladder/address/addressFormat";
import { uid } from "../../samples/demoProgram";
import type { ValueFormat } from "../../lib/valueFormat";
import type {
  WatchAccess,
  WatchColor,
  WatchColorCondition,
  WatchItem,
  WatchTable,
  WatchWriteMode,
} from "../../types";
import {
  defaultWatchColors,
  normalizeWatchColors,
  resolveWatchAddress,
} from "../../project/watchTables";
import { normalizeRange } from "../../project/watchRange";
import { WATCH_FROM_LADDER } from "./helpers";
import { WatchLayout } from "./watch.svelte";

export class WatchItems extends WatchLayout {
  addWatchItem(tableId: string, sectionId: string, rawAddress: string): boolean {
    const address = resolveWatchAddress(rawAddress, this.symbols);
    if (!address) {
      this.problem = t("Nieprawidłowy tag lub adres: {0}", rawAddress || t("(puste)"));
      return false;
    }
    const table = this.watchTables.find((table) => table.id === tableId);
    if (!table) return false;
    const duplicate = table.sections.some((s) =>
      s.items.some((item) => item.address.toUpperCase() === address.toUpperCase()),
    );
    if (duplicate) {
      this.message = t("Zmienna {0} jest już w tej tabeli", address);
      return false;
    }
    const parsed = parseVarString(address);
    const symbol = parsed
      ? this.symbols.find(
          (s) => s.area === parsed.address.area && s.index === parsed.address.index,
        )
      : undefined;
    this.updateWatchTable(tableId, (table) => ({
      ...table,
      sections: table.sections.map((s) =>
        s.id === sectionId
          ? {
              ...s,
              items: [
                ...s.items,
                { id: uid("wi"), address, ...(symbol ? { tagId: symbol.id } : {}) },
              ],
            }
          : s,
      ),
    }));
    this.message = t("Dodano {0} do tabeli Watch/Force", address);
    return true;
  }

  /**
   * Puts addresses in a section of the open table. Without a section they go to
   * the one for signals from the diagram, which is made when it is missing.
   * Addresses that the table already has are left out.
   */
  addWatchAddresses(
    addresses: string[],
    wanted?: string,
  ): { sectionId: string; added: string[]; skipped: string[] } | null {
    this.ensureSelectedWatchTable();
    const table = this.currentWatchTable;
    if (!table) return null;
    const known = new Set(table.sections.flatMap((s) => s.items.map((i) => i.address.toUpperCase())));
    const added = addresses.filter((a) => !known.has(a.toUpperCase()));
    const skipped = addresses.filter((a) => known.has(a.toUpperCase()));
    const target =
      table.sections.find((s) => s.id === wanted) ??
      table.sections.find((s) => s.name === WATCH_FROM_LADDER) ??
      // A table that is still empty needs no second section.
      (table.sections.every((s) => s.items.length === 0) ? table.sections[0] : undefined);
    const sectionId = target?.id ?? uid("ws");
    if (added.length === 0) return { sectionId, added, skipped };
    const items = added.map((address): WatchItem => {
      const at = parseVarString(address)?.address;
      const tag = at && this.symbols.find((s) => s.area === at.area && s.index === at.index);
      return { id: uid("wi"), address, ...(tag ? { tagId: tag.id } : {}) };
    });
    this.updateWatchTable(table.id, (table) => ({
      ...table,
      sections: target
        ? table.sections.map((s) =>
            s.id === target.id ? { ...s, collapsed: false, items: [...s.items, ...items] } : s,
          )
        : [...table.sections, { id: sectionId, name: WATCH_FROM_LADDER, items }],
    }));
    return { sectionId, added, skipped };
  }

  addAllSymbolsToWatchTable(tableId: string) {
    const table = this.watchTables.find((table) => table.id === tableId);
    if (!table) return;
    const existing = new Set(
      table.sections.flatMap((s) => s.items.map((item) => item.address.toUpperCase())),
    );
    const items = this.symbols
      .map((s) => ({
        address: s.address_display || formatAddress({ area: s.area, index: s.index }),
        tagId: s.id,
      }))
      .filter((item) => !existing.has(item.address.toUpperCase()))
      .map(({ address, tagId }) => ({ id: uid("wi"), address, tagId }));
    if (items.length === 0) {
      this.message = t("Wszystkie tagi są już w tej tabeli Watch/Force");
      return;
    }
    this.updateWatchTable(tableId, (table) => ({
      ...table,
      sections: [...table.sections, { id: uid("ws"), name: t("Wszystkie tagi"), items }],
    }));
    this.message = t("Dodano {0} tagów do tabeli {1}", items.length, table.name);
  }

  removeWatchItem(tableId: string, sectionId: string, itemId: string) {
    this.updateWatchTable(tableId, (table) => ({
      ...table,
      sections: table.sections.map((s) =>
        s.id === sectionId ? { ...s, items: s.items.filter((item) => item.id !== itemId) } : s,
      ),
    }));
  }

  protected updateWatchItem(
    tableId: string,
    sectionId: string,
    itemId: string,
    change: (item: WatchItem) => WatchItem,
  ) {
    this.updateWatchTable(tableId, (table) => ({
      ...table,
      sections: table.sections.map((s) =>
        s.id === sectionId
          ? { ...s, items: s.items.map((item) => (item.id === itemId ? change(item) : item)) }
          : s,
      ),
    }));
  }

  setWatchItemAccess(tableId: string, sectionId: string, itemId: string, access: WatchAccess) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({ ...item, access }));
  }

  setWatchItemColor(tableId: string, sectionId: string, itemId: string, colorId: string | null) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({
      ...item,
      colorId: colorId || null,
      colorWhen: item.colorWhen ?? "on",
    }));
  }

  setWatchItemColorWhen(
    tableId: string,
    sectionId: string,
    itemId: string,
    colorWhen: WatchColorCondition,
  ) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({ ...item, colorWhen }));
  }

  moveWatchItem(tableId: string, sectionId: string, itemId: string, direction: -1 | 1) {
    this.updateWatchTable(tableId, (table) => ({
      ...table,
      sections: table.sections.map((s) => {
        if (s.id !== sectionId) return s;
        const from = s.items.findIndex((item) => item.id === itemId);
        const to = from + direction;
        if (from < 0 || to < 0 || to >= s.items.length) return s;
        const items = [...s.items];
        const [moved] = items.splice(from, 1);
        if (moved) items.splice(to, 0, moved);
        return { ...s, items };
      }),
    }));
  }

  setWatchItemWriteMode(
    tableId: string,
    sectionId: string,
    itemId: string,
    writeMode: WatchWriteMode,
  ) {
    this.updateWatchItem(tableId, sectionId, itemId, (item) => ({ ...item, writeMode }));
  }

  setWatchItemFormat(tableId: string, sectionId: string, itemId: string, format: ValueFormat) {
    this.updateWatchItem(tableId, sectionId, itemId, ({ format: _, ...item }) => (format === "dec" ? item : { ...item, format }));
  }

  setWatchItemRange(tableId: string, sectionId: string, itemId: string, patch: Pick<WatchItem, "slider" | "min" | "max">) {
    this.updateWatchItem(tableId, sectionId, itemId, ({ slider, min, max, ...item }) => ({ ...item, ...normalizeRange({ slider, min, max, ...patch }) }));
  }

  protected colorsOf(table: WatchTable): WatchColor[] {
    return table.colors?.length ? table.colors : defaultWatchColors();
  }

  setWatchColor(
    tableId: string,
    colorId: string,
    patch: Partial<Pick<WatchColor, "name" | "background" | "foreground">>,
  ) {
    this.updateWatchTable(tableId, (table) => ({
      ...table,
      colors: normalizeWatchColors(this.colorsOf(table)).map((c) =>
        c.id === colorId ? { ...c, ...patch } : c,
      ),
    }));
  }

  addWatchColor(tableId: string) {
    this.updateWatchTable(tableId, (table) => {
      const colors = normalizeWatchColors(this.colorsOf(table));
      let n = colors.length + 1;
      while (colors.some((c) => c.id === `c${String(n).padStart(2, "0")}`)) n++;
      const palette = defaultWatchColors();
      const sample = palette[(colors.length) % palette.length]!;
      colors.push({
        id: `c${String(n).padStart(2, "0")}`,
        name: t("Kolor {0}", n),
        background: sample.background,
        foreground: sample.foreground,
      });
      return { ...table, colors };
    });
  }

  removeWatchColor(tableId: string, colorId: string) {
    this.updateWatchTable(tableId, (table) => {
      const colors = normalizeWatchColors(this.colorsOf(table));
      if (colors.length <= 1) return table;
      return {
        ...table,
        colors: colors.filter((c) => c.id !== colorId),
        sections: table.sections.map((s) => ({
          ...s,
          items: s.items.map((item) =>
            item.colorId === colorId ? { ...item, colorId: null } : item,
          ),
        })),
      };
    });
  }
}
