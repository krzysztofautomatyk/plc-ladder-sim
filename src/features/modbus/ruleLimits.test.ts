import { describe, expect, it, vi } from "vitest";
import type { MemoryConfig, ModbusMapEntry } from "../../shared/types";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({ api: {}, listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn() }));
const { areaFits, fittingRule, ruleMaxima, tableFits } = await import("./modbusDraft.svelte");
const { lastIndex } = await import("../symbols/symbolDraft.svelte");

const sizes: MemoryConfig = {
  inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256,
};
const rule = (patch: Partial<ModbusMapEntry> = {}): ModbusMapEntry => ({
  id: "r", enabled: true, mapping_type: "direct", symbol_name: "", plc_area: "coil", plc_start: 0,
  plc_bit_offset: 0, modbus_table: "coil", modbus_start: 0, length: 1, is_write_protected: false, comment: "",
  ...patch,
});

describe("what a Modbus rule can hold", () => {
  it("keeps the whole span inside both address spaces", () => {
    expect(ruleMaxima(rule({ length: 10 }), sizes)).toEqual({ plcStart: 4086, modbusStart: 65526, length: 4096 });
    expect(ruleMaxima(rule({ plc_start: 4090 }), sizes).length).toBe(6);
    expect(ruleMaxima(rule({ mapping_type: "bit_to_register" }), sizes).plcStart).toBe(4080);
    expect(ruleMaxima(rule({ mapping_type: "register_to_bit", plc_area: "input_reg" }), sizes)).toMatchObject({
      plcStart: 1023,
      modbusStart: 65520,
    });
  });

  it("joins bits with bits and words with words, as the backend asks", () => {
    expect(tableFits(rule(), "holding")).toBe(false);
    expect(tableFits(rule({ plc_area: "holding" }), "holding")).toBe(true);
    expect(tableFits(rule({ mapping_type: "bit_to_register" }), "coil")).toBe(false);
    expect(areaFits("bit_to_register", "holding")).toBe(false);
    expect(areaFits("register_to_bit", "holding")).toBe(true);
  });

  it("moves along what does not fit after a change", () => {
    expect(fittingRule(rule({ plc_area: "holding" }), sizes).modbus_table).toBe("holding");
    expect(fittingRule(rule({ mapping_type: "register_to_bit", modbus_table: "holding" }), sizes)).toMatchObject({
      plc_area: "holding",
      modbus_table: "coil",
      length: 16,
    });
    expect(
      fittingRule(rule({ plc_area: "input_reg", modbus_table: "input_reg", plc_start: 4000, length: 50 }), sizes),
    ).toMatchObject({ plc_start: 1023, length: 1 });
    const good = rule({ plc_start: 5, length: 20, modbus_start: 100 });
    expect(fittingRule(good, sizes)).toEqual(good);
  });

  it("ends the address of a tag with the allocation", () => {
    expect(lastIndex("discrete", { ...sizes, inputs: 128 })).toBe(127);
    expect(lastIndex("input_reg", sizes)).toBe(1023);
    // The timer and counter banks lie above the user registers.
    expect(lastIndex("holding", { ...sizes, data16: 100 })).toBe(4095);
  });
});
