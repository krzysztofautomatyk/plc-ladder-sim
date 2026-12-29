/**
 * The Modbus map as a register table for a SCADA engineer: one row for each
 * Modbus address, and the same as CSV.
 */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { MemArea, ModbusMapSnapshot, ModbusTable, PlcSymbol } from "../../shared/types";
import { formatAddress } from "../../shared/ladder/address/addressFormat";

export interface RegisterRow {
  table: ModbusTable;
  address: number;
  /** As many SCADA systems count: 40101 is holding register 100. */
  reference: string;
  plc: string;
  tag: string;
  writable: boolean;
  comment: string;
}

const DIGIT: Record<ModbusTable, string> = { coil: "0", discrete: "1", input_reg: "3", holding: "4" };
const ORDER: ModbusTable[] = ["coil", "discrete", "input_reg", "holding"];
export const TABLE_NAMES = perLanguage((): Record<ModbusTable, string> => ({
  coil: t("Coil (FC01/05/15)"),
  discrete: t("Discrete input (FC02)"),
  input_reg: t("Input register (FC04)"),
  holding: t("Holding register (FC03/06/16)"),
}));

export function reference(table: ModbusTable, address: number): string {
  const number = address + 1;
  return DIGIT[table] + String(number).padStart(number <= 9999 ? 4 : 5, "0");
}

export function registerRows(map: ModbusMapSnapshot, tags: PlcSymbol[]): RegisterRow[] {
  const names = new Map(tags.map((t) => [`${t.area}:${t.index}`, t.name]));
  const text = (area: MemArea, index: number) => formatAddress({ area, index });
  const rows: RegisterRow[] = [];
  for (const e of map.entries) {
    if (!e.enabled) continue;
    const type = e.mapping_type ?? "direct";
    const row = (offset: number, plc: string, tag: string) =>
      rows.push({
        table: e.modbus_table,
        address: e.modbus_start + offset,
        reference: reference(e.modbus_table, e.modbus_start + offset),
        plc,
        tag,
        writable: !e.is_write_protected && (e.modbus_table === "coil" || e.modbus_table === "holding"),
        comment: e.comment ?? "",
      });
    const name = (index: number) => names.get(`${e.plc_area}:${index}`) ?? "";
    if (type === "bit_to_register") {
      row(0, `${text(e.plc_area, e.plc_start)}..${text(e.plc_area, e.plc_start + 15)}`, e.symbol_name);
    } else if (type === "register_to_bit") {
      for (let bit = 0; bit < 16; bit++) row(bit, `${text(e.plc_area, e.plc_start)}.${bit}`, name(e.plc_start));
    } else {
      for (let i = 0; i < (e.length ?? 1); i++) row(i, text(e.plc_area, e.plc_start + i), name(e.plc_start + i));
    }
  }
  return rows.sort((a, b) => ORDER.indexOf(a.table) - ORDER.indexOf(b.table) || a.address - b.address);
}

/** With semicolons and a byte order mark, as Excel in a Polish Windows wants it. */
export function registerCsv(rows: RegisterRow[]): string {
  const cell = (value: string | number) => {
    let text = String(value);
    // A spreadsheet would run a comment that starts like a formula.
    if (/^[=+\-@\t\r]/.test(text)) text = `'${text}`;
    return /[;"\n\r]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
  };
  const lines = [
    [t("Tabela"), t("Adres Modbus (od 0)"), t("Numer SCADA"), t("Adres PLC"), "Tag", t("Dostęp"), t("Opis")],
    ...rows.map((r) => [
      TABLE_NAMES()[r.table],
      r.address,
      r.reference,
      r.plc,
      r.tag,
      r.writable ? t("odczyt i zapis") : t("odczyt"),
      r.comment,
    ]),
  ];
  return "\uFEFF" + lines.map((line) => line.map(cell).join(";")).join("\r\n") + "\r\n";
}
