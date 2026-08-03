import { describe, expect, it } from "vitest";
import {
  exportWaterTankRegisterMapJson,
  waterTankRegisterTable,
} from "./waterTankModbusMap";

describe("exportWaterTankRegisterMapJson", () => {
  it("exports a valid JSON string containing descriptions and data types", () => {
    const jsonStr = exportWaterTankRegisterMapJson();
    expect(typeof jsonStr).toBe("string");

    const parsed = JSON.parse(jsonStr);
    expect(parsed.title).toContain("Water Tank Modbus Register Map");
    expect(parsed.device).toBe("Water_Tank_Dual_Pump");
    expect(parsed.protocol).toBe("Modbus TCP");
    expect(Array.isArray(parsed.registers)).toBe(true);
    expect(parsed.registers.length).toBeGreaterThan(10);

    const hr100 = parsed.registers.find((r: any) => r.modbus_hr === 100);
    expect(hr100).toBeDefined();
    expect(hr100.symbol).toBe("DI_PACK");
    expect(hr100.plc_location).toBe("I0…I15");
    expect(hr100.access).toBe("R");
    expect(hr100.data_type).toBe("WORD (16-bit packed discrete inputs)");
    expect(hr100.description).toContain("Wejścia dyskretne");
    expect(Array.isArray(hr100.bits)).toBe(true);
    expect(hr100.bits[0].tag).toBe("I0");

    const hr104 = parsed.registers.find((r: any) => r.modbus_hr === 104);
    expect(hr104).toBeDefined();
    expect(hr104.symbol).toBe("LEVEL_cm");
    expect(hr104.plc_location).toBe("R100");
    expect(hr104.access).toBe("R/W");
    expect(hr104.data_type).toBe("INT (16-bit holding register)");
    expect(hr104.description).toContain("Poziom 0…1000 cm");
  });

  it("includes live values and calculated bit states when liveValueGetter is provided", () => {
    const mockGetter = (row: any) => {
      if (row.hr === 100) return 0b0000000000000001; // bit 0 (I0) set
      if (row.hr === 104) return 750;
      return 0;
    };

    const jsonStr = exportWaterTankRegisterMapJson(
      waterTankRegisterTable(),
      mockGetter,
      5020
    );
    const parsed = JSON.parse(jsonStr);

    const hr100 = parsed.registers.find((r: any) => r.modbus_hr === 100);
    expect(hr100.live_value).toBe(1);
    expect(hr100.live_hex).toBe("0x0001");
    expect(hr100.bits[0].state).toBe(1);
    expect(hr100.bits[1].state).toBe(0);

    const hr104 = parsed.registers.find((r: any) => r.modbus_hr === 104);
    expect(hr104.live_value).toBe(750);
    expect(hr104.live_hex).toBe("0x02EE");
  });
});
