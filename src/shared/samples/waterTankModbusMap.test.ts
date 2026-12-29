import { describe, it, expect } from "vitest";
import shippedMap from "../../../programs/water_tank_modbus_map.json";
import {
  createWaterTankModbusMap,
  waterTankRegisterTable,
} from "./waterTankModbusMap";

describe("createWaterTankModbusMap (HR100–150)", () => {
  it("packs I/Q/M into HR100–103 and process from HR104", () => {
    const m = createWaterTankModbusMap();
    const byHr = (hr: number) =>
      m.entries.find((e) => e.modbus_table === "holding" && e.modbus_start === hr);

    expect(byHr(100)?.mapping_type).toBe("bit_to_register");
    expect(byHr(100)?.plc_area).toBe("discrete");
    expect(byHr(101)?.plc_area).toBe("coil");
    expect(byHr(102)?.plc_area).toBe("memory_bit");
    expect(byHr(102)?.plc_start).toBe(0);
    expect(byHr(103)?.plc_start).toBe(16);

    const level = byHr(104);
    expect(level?.mapping_type).toBe("direct");
    expect(level?.plc_start).toBe(100);
    expect(level?.symbol_name).toBe("LEVEL_cm");

    const sp = byHr(108);
    expect(sp?.plc_start).toBe(105); // SP_STOP
  });

  it("keeps all mapped HR addresses in 100…121", () => {
    const m = createWaterTankModbusMap();
    for (const e of m.entries) {
      if (e.modbus_table !== "holding") continue;
      expect(e.modbus_start).toBeGreaterThanOrEqual(100);
      expect(e.modbus_start).toBeLessThanOrEqual(121);
    }
  });

  it("has no overlapping holding addresses", () => {
    const m = createWaterTankModbusMap();
    const seen = new Set<number>();
    for (const e of m.entries) {
      if (e.modbus_table !== "holding") continue;
      expect(seen.has(e.modbus_start), `dup HR${e.modbus_start}`).toBe(false);
      seen.add(e.modbus_start);
    }
  });
});

describe("Water Tank map write surface", () => {
  const RW_HOLDING = [104, 105, 106, 108, 109, 110];

  it("turns identity fallback off and stays in strict mode", () => {
    const m = createWaterTankModbusMap();
    expect(m.identity_fallback).toBe(false);
    expect(m.write_protect_mode).toBe("strict");
  });

  it("leaves only the six R/W holding registers unprotected", () => {
    const writable = createWaterTankModbusMap()
      .entries.filter((e) => !e.is_write_protected)
      .map((e) => [e.modbus_table, e.modbus_start, e.length]);
    expect(writable).toEqual(RW_HOLDING.map((hr) => ["holding", hr, 1]));
  });

  it.each([
    { table: "coil", area: "coil", length: 16 },
    { table: "discrete", area: "discrete", length: 16 },
    { table: "input_reg", area: "input_reg", length: 8 },
  ])("exposes $table 0…$length read-only from the same PLC index", ({ table, area, length }) => {
    const rules = createWaterTankModbusMap().entries.filter((e) => e.modbus_table === table);
    expect(rules).toHaveLength(1);
    expect(rules[0]).toMatchObject({
      enabled: true,
      mapping_type: "direct",
      plc_area: area,
      plc_start: 0,
      modbus_start: 0,
      length,
      is_write_protected: true,
    });
  });

  it("ships the same map as programs/water_tank_modbus_map.json", () => {
    expect(shippedMap).toEqual(createWaterTankModbusMap());
  });

  it("marks HR122–150 as not accessible and names the exception", () => {
    const reserved = waterTankRegisterTable().filter((r) => r.hr >= 122);
    expect(reserved).toHaveLength(29);
    for (const row of reserved) {
      expect(row.access, `HR${row.hr}`).toBe("—");
      expect(row.description, `HR${row.hr}`).toContain("0x02");
    }
  });

  it("offers R/W on exactly the six writable registers", () => {
    const rw = waterTankRegisterTable()
      .filter((r) => r.access === "R/W")
      .map((r) => r.hr);
    expect(rw).toEqual(RW_HOLDING);
  });
});

describe("waterTankRegisterTable", () => {
  it("covers HR 100…150 inclusive", () => {
    const t = waterTankRegisterTable();
    expect(t[0].hr).toBe(100);
    expect(t[t.length - 1].hr).toBe(150);
    expect(t).toHaveLength(51);
  });

  it("documents bit packs on HR100–103", () => {
    const t = waterTankRegisterTable();
    expect(t.find((r) => r.hr === 100)?.bits?.length).toBe(16);
    expect(t.find((r) => r.hr === 101)?.bits?.some((b) => b.tag === "Q0")).toBe(true);
    expect(t.find((r) => r.hr === 102)?.bits?.some((b) => b.tag === "M2")).toBe(true);
  });
});
