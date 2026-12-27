import { describe, expect, it } from "vitest";
import type { ModbusMapEntry, ModbusMapSnapshot, PlcSymbol } from "../../shared/lib/types";
import { reference, registerCsv, registerRows } from "./registerTable";

const entry = (over: Partial<ModbusMapEntry>): ModbusMapEntry => ({
  id: "e", enabled: true, mapping_type: "direct", symbol_name: "", plc_area: "holding", plc_start: 0,
  plc_bit_offset: 0, modbus_table: "holding", modbus_start: 0, length: 1, is_write_protected: true, comment: "",
  ...over,
});
const map = (...entries: ModbusMapEntry[]): ModbusMapSnapshot => ({
  entries, identity_fallback: false, write_protect_mode: "strict",
});
const level: PlcSymbol = {
  id: "t", name: "Level", area: "holding", index: 101, data_type: "word", comment: "", address_display: "R101",
};

describe("the register table", () => {
  it("counts like a SCADA system", () => {
    expect(reference("holding", 100)).toBe("40101");
    expect(reference("coil", 0)).toBe("00001");
    expect(reference("discrete", 9)).toBe("10010");
    expect(reference("input_reg", 9998)).toBe("39999");
    expect(reference("holding", 9999)).toBe("410000");
  });

  it("has a row for each address, in order, with tags", () => {
    const rows = registerRows(
      map(
        entry({ plc_start: 100, modbus_start: 10, length: 2, is_write_protected: false }),
        entry({ plc_area: "coil", mapping_type: "bit_to_register", modbus_start: 0, symbol_name: "Motor" }),
        entry({ plc_area: "coil", modbus_table: "coil", modbus_start: 5 }),
        entry({ enabled: false, modbus_start: 50 }),
      ),
      [level],
    );
    expect(rows.map((r) => [r.reference, r.plc, r.tag, r.writable])).toEqual([
      ["00006", "Q0", "", false],
      ["40001", "Q0..Q15", "Motor", false],
      ["40011", "R100", "", true],
      ["40012", "R101", "Level", true],
    ]);
  });

  it("spreads a word over 16 bits", () => {
    const rows = registerRows(
      map(entry({ plc_start: 101, mapping_type: "register_to_bit", modbus_table: "coil", modbus_start: 32 })),
      [level],
    );
    expect(rows).toHaveLength(16);
    expect(rows[15]).toMatchObject({ address: 47, plc: "R101.15", tag: "Level" });
  });

  it("keeps separators and formulas of a comment out of the spreadsheet", () => {
    const rows = registerRows(map(entry({ comment: '=1+1;"x"' })), []);
    const line = registerCsv(rows).split("\r\n")[1];
    expect(line).toBe(`Holding register (FC03/06/16);0;40001;R0;;odczyt;"'=1+1;""x"""`);
  });
});
