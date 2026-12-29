import { describe, expect, it } from "vitest";
import type { MemorySnapshot, ModbusMapSnapshot, PlcSymbol } from "../../shared/types";
import { createWaterTankModbusMap } from "../../shared/samples/waterTankModbusMap";
import {
  buildProjectRegisterRows,
  exportProjectRegisterMapJson,
  modbusMapSignature,
  registerLiveValue,
} from "./projectRegisterMap";

const tag = (
  name: string,
  area: PlcSymbol["area"],
  index: number,
  comment: string,
): PlcSymbol => ({
  id: `${area}_${index}`,
  name,
  area,
  index,
  data_type: area === "holding" ? "word" : "bool",
  comment,
  address_display: "",
});

const TAGS: PlcSymbol[] = [
  tag("Start_PB", "discrete", 0, "Start linii"),
  tag("Safety_T1", "discrete", 13, "Obecność operatora"),
  tag("Motor_T1", "coil", 0, "Silnik stołu 1"),
  tag("Line_Run", "memory_bit", 0, "Praca linii"),
  tag("Parts_In", "holding", 20, "Elementy wprowadzone [szt.]"),
];

const TRANSPORT_MAP: ModbusMapSnapshot = {
  identity_fallback: false,
  write_protect_mode: "strict",
  entries: [
    {
      id: "hr400",
      enabled: true,
      mapping_type: "bit_to_register",
      symbol_name: "Start_PB",
      plc_area: "discrete",
      plc_start: 0,
      plc_bit_offset: 0,
      modbus_table: "holding",
      modbus_start: 400,
      length: 1,
      is_write_protected: false,
      comment: "HR400 (RW): I0–I15",
    },
    {
      id: "hr402",
      enabled: true,
      mapping_type: "bit_to_register",
      symbol_name: "Motor_T1",
      plc_area: "coil",
      plc_start: 0,
      plc_bit_offset: 0,
      modbus_table: "holding",
      modbus_start: 402,
      length: 1,
      is_write_protected: true,
      comment: "HR402 (RO): Q0–Q15",
    },
    {
      id: "hr410",
      enabled: true,
      mapping_type: "bit_to_register",
      symbol_name: "Line_Run",
      plc_area: "memory_bit",
      plc_start: 0,
      plc_bit_offset: 0,
      modbus_table: "holding",
      modbus_start: 410,
      length: 1,
      is_write_protected: true,
      comment: "HR410 (RO): M0–M15",
    },
    {
      id: "hr420",
      enabled: true,
      mapping_type: "direct",
      symbol_name: "Parts_In",
      plc_area: "holding",
      plc_start: 20,
      plc_bit_offset: 0,
      modbus_table: "holding",
      modbus_start: 420,
      length: 1,
      is_write_protected: true,
      comment: "HR420–HR423 (RO): liczniki",
    },
    {
      id: "disabled",
      enabled: false,
      mapping_type: "direct",
      symbol_name: "Disabled",
      plc_area: "holding",
      plc_start: 99,
      modbus_start: 0,
      modbus_table: "holding",
      length: 1,
      is_write_protected: true,
      comment: "ignored",
    },
  ],
};

function memory(): MemorySnapshot {
  const snap: MemorySnapshot = {
    coils: Array(128).fill(false),
    discrete_inputs: Array(128).fill(false),
    holding_registers: Array(64).fill(0),
    input_registers: Array(32).fill(0),
    memory_bits: Array(256).fill(false),
    memory_words: Array(64).fill(0),
    run_state: "run",
    scan_count: 0,
    last_scan_us: 0,
    cycle_ms: 20,
    program_hash: "",
    program_version: "",
    fault_code: 0,
    fault_message: "",
  };
  snap.discrete_inputs[0] = true;
  snap.discrete_inputs[13] = true;
  snap.coils[0] = true;
  snap.memory_bits[0] = true;
  snap.holding_registers[20] = 7;
  return snap;
}

describe("project register map", () => {
  it("builds HR rows, packed bits and live values from the saved project map", () => {
    const rows = buildProjectRegisterRows(TRANSPORT_MAP, TAGS);
    expect(rows.map((r) => r.hr)).toEqual([400, 402, 410, 420]);
    expect(rows.every((r) => r.table === "holding")).toBe(true);

    const hr400 = rows.find((r) => r.hr === 400)!;
    expect(hr400.reference).toBe("40401");
    expect(hr400.access).toBe("R/W");
    expect(hr400.symbol).toBe("Start_PB");
    expect(hr400.plc).toBe("I0…I15");
    expect(hr400.bits).toHaveLength(16);
    expect(hr400.bits?.[0]).toMatchObject({ tag: "I0", meaning: "Start_PB — Start linii" });
    expect(hr400.bits?.[13]).toMatchObject({ tag: "I13", meaning: "Safety_T1 — Obecność operatora" });
    expect(hr400.bits?.[1].meaning).toBe("— rezerwa");

    const hr402 = rows.find((r) => r.hr === 402)!;
    expect(hr402.access).toBe("R");
    const hr410 = rows.find((r) => r.hr === 410)!;
    const hr420 = rows.find((r) => r.hr === 420)!;
    expect(hr420.symbol).toBe("Parts_In");
    expect(hr420.description).toBe("Elementy wprowadzone [szt.]");

    const mem = memory();
    expect(registerLiveValue(hr400.live, mem)).toBe((1 << 0) | (1 << 13));
    expect(registerLiveValue(hr402.live, mem)).toBe(1);
    expect(registerLiveValue(hr410.live, mem)).toBe(1);
    expect(registerLiveValue(hr420.live, mem)).toBe(7);
  });

  it("exports the current project map as JSON, not the Water Tank table", () => {
    const rows = buildProjectRegisterRows(TRANSPORT_MAP, TAGS);
    const mem = memory();
    const parsed = JSON.parse(
      exportProjectRegisterMapJson(rows, "Transport_5_Stolow_Operator_v3", (r) => registerLiveValue(r.live, mem), 5020),
    );
    expect(parsed.title).toBe(
      "Transport_5_Stolow_Operator_v3 Modbus Register Map (HR 400–420)",
    );
    expect(parsed.device).toBe("Transport_5_Stolow_Operator_v3");
    expect(parsed.protocol).toBe("Modbus TCP");
    expect(parsed.total_registers).toBe(4);
    expect(parsed.registers.map((r: { modbus_hr: number }) => r.modbus_hr)).toEqual([
      400, 402, 410, 420,
    ]);
    const hr400 = parsed.registers[0];
    expect(hr400.modbus_table).toBe("4x Holding Registers (FC03/FC06/FC16)");
    expect(hr400.access).toBe("R/W");
    expect(hr400.live_value).toBe((1 << 0) | (1 << 13));
    expect(hr400.live_hex).toBe("0x2001");
    expect(hr400.bits[0]).toMatchObject({ bit: 0, tag: "I0", state: 1 });
    expect(hr400.bits[1]).toMatchObject({ bit: 1, tag: "I1", state: 0 });
  });

  it("recognises the Water Tank map separately from a project map", () => {
    expect(modbusMapSignature(createWaterTankModbusMap())).toBe(
      modbusMapSignature(createWaterTankModbusMap()),
    );
    expect(modbusMapSignature(createWaterTankModbusMap())).not.toBe(
      modbusMapSignature(TRANSPORT_MAP),
    );
  });
});
