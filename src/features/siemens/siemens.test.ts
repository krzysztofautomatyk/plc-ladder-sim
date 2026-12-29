import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  return {
    ...real,
    api: {
      ...real.api,
      updateProgram: vi.fn(async (p) => ({ ok: true, data: { name: p.name, version: "1", hash: "h", instruction_count: 1 } })),
      setSymbols: vi.fn(async (symbols) => ({ ok: true, data: { symbols } })),
      saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })),
    },
  };
});

import {
  formatAddress,
  parseVarString,
  setNotation,
} from "../../shared/ladder/address/addressFormat";
import { stationContent, stationWatchTable } from "../../shared/samples/siemensStation";
import { parseProjectFile } from "../../shared/project/watchTables";
import { plc } from "../../shared/stores/plc.svelte";
import { accessOf, membersOf, parseValue, valueText } from "../../shared/project/siemensBlocks";
import { siemens } from "./siemens.svelte";

const block = (name: string) => siemens.blocks.find((b) => b.name === name)!;
const tag = (name: string) => plc.symbols.find((s) => s.name === name)!;
const notes = () => plc.mainProgram.program.metadata;

beforeEach(async () => {
  await plc.newProject("Stacja", "siemens", stationContent(), stationWatchTable());
});
afterEach(() => setNotation("plc_sim"));

describe("numbers of blocks", () => {
  it("every block has one, and no two of a kind share it", () => {
    expect(block("Main")).toMatchObject({ kind: "OB", number: 1 });
    expect(block("Pomiary")).toMatchObject({ kind: "FC", number: 2 });
    expect(block("Data_block_1")).toMatchObject({ kind: "DB", number: 1 });
    expect(block("IEC_Timer_0_DB").instance).toEqual({ timer: true, number: 0 });
    for (const kind of ["FC", "DB"]) {
      const numbers = siemens.blocks.filter((b) => b.kind === kind).map((b) => b.number);
      expect(new Set(numbers).size).toBe(numbers.length);
    }
  });

  it("can be chosen, but not twice, and go along to TIA Portal", async () => {
    expect(await siemens.changeBlock(block("Alarmy").key, "Alarmy", 2)).toContain("Pomiary");
    expect(await siemens.changeBlock(block("Alarmy").key, "Alarmy", 40)).toBe("");
    const sent = plc.tiaProject();
    expect(sent.programs.find((p) => p.name === "Alarmy")!.program.metadata["tia:number"]).toBe("40");
    expect(sent.programs[0]!.program.metadata["tia:dbnumber:IEC_Timer_0_DB"]).toBe(String(block("IEC_Timer_0_DB").number));
  });
});

describe("folders", () => {
  it("hold blocks, and give them back when they go", () => {
    expect(siemens.addGroup("", "Pompy")).toBe("");
    expect(siemens.addGroup("Pompy", "Silniki")).toBe("");
    expect(siemens.addGroup("", "pompy")).toContain("zajęta");
    siemens.move(block("Alarmy").key, "Pompy/Silniki");
    expect(block("Alarmy").group).toBe("Pompy/Silniki");
    siemens.move(block("Main").key, "Pompy");
    expect(block("Main").group).toBe("");
    expect(siemens.renameGroup("Pompy", "Napedy")).toBe("");
    expect(block("Alarmy").group).toBe("Napedy/Silniki");
    siemens.removeGroup("Napedy/Silniki");
    expect(block("Alarmy").group).toBe("Napedy");
    siemens.removeGroup("Napedy");
    expect(block("Alarmy").group).toBe("");
    expect(siemens.groups).toEqual([]);
  });

  it("stay when they are empty, also in the file", () => {
    siemens.addGroup("", "Pusta");
    const saved = parseProjectFile(JSON.stringify(plc.buildProjectFile())).project!;
    expect(saved.programs!.find((p) => p.kind === "main")!.program.metadata["tia:groups"]).toBe("Pusta");
  });
});

describe("a data block", () => {
  const create = async () => {
    expect(siemens.addBlock("DB", "Receptura", null, "")).toBe("");
    await siemens.addMember("Receptura");
    await siemens.addMember("Receptura", "bool");
    return membersOf("Receptura", plc.symbols);
  };

  it("is there before it has a member", () => {
    siemens.addBlock("DB", "Pusty", 77, "");
    expect(block("Pusty").number).toBe(77);
    expect(plc.view).toBe("db");
    expect(siemens.addBlock("DB", "pusty", null, "")).toContain("zajęta");
    expect(siemens.addBlock("DB", "Inny", 77, "")).toContain("Pusty");
  });

  it("gives its members names in place of addresses", async () => {
    const [word] = await create();
    expect(await siemens.renameMember("Receptura", word!, "Czas")).toBe("");
    const time = tag("Receptura.Czas");
    const address = { area: time.area, index: time.index };
    expect(formatAddress(address)).toBe("Receptura.Czas");
    expect(formatAddress({ ...address, bit: 3 })).toBe("Receptura.Czas.X3");
    expect(parseVarString("receptura.czas")?.address).toEqual(address);
    expect(parseVarString("Receptura.Czas.X3")?.address).toEqual({ ...address, bit: 3 });
    expect(await siemens.renameMember("Receptura", time, "Zmienna_2")).toContain("zajęta");
  });

  it("keeps start values with their sign, and drops them with the block", async () => {
    const [word] = await create();
    const seeds = plc.seeds.length;
    siemens.setStart(word!, parseValue("-5", "int")!);
    expect(valueText(siemens.startOf(word!), "int")).toBe("-5");
    expect(plc.seeds).toHaveLength(seeds + 1);
    expect(await siemens.removeDb("Receptura")).toBe("");
    expect(plc.seeds).toHaveLength(seeds);
    expect(block("Receptura")).toBeUndefined();
    expect(Object.keys(notes()).some((k) => k.includes("Receptura"))).toBe(false);
  });

  it("is renamed with everything that belongs to it", async () => {
    await create();
    expect(await siemens.changeBlock("db:Receptura", "Przepis", 50)).toBe("");
    expect(block("Przepis").number).toBe(50);
    expect(block("Receptura")).toBeUndefined();
    expect(membersOf("Przepis", plc.symbols)).toHaveLength(2);
  });

  it("does not move a member that the program uses to another memory", async () => {
    expect(await siemens.retype("Data_block_1", tag("Poziom_cm"), "bool")).toContain("używają");
    const [word] = await create();
    expect(await siemens.retype("Receptura", word!, "bool")).toBe("");
    expect(plc.symbols.find((s) => s.id === word!.id)!.area).toBe("memory_bit");
  });

  it("without optimized access is retentive as a whole", async () => {
    await siemens.setAccess(tag("Poziom_cm"), { retain: true });
    expect(membersOf("Data_block_1", plc.symbols).every((t) => accessOf(t).retain)).toBe(true);
    await siemens.setAccess(tag("Poziom_cm"), { retain: false });
    // Nothing is stored where all is as usual.
    expect(tag("Poziom_cm").siemens).toBeUndefined();
  });
});

describe("types that the simulator does not calculate", () => {
  const names = (db: string) => siemens.members(db).map((m) => m.name);
  const member = (db: string, name: string) => siemens.members(db).find((m) => m.name === name)!;
  const create = async () => {
    siemens.addBlock("DB", "Receptura", null, "");
    for (let i = 0; i < 3; i++) await siemens.addMember("Receptura");
  };

  it("are declared, and the member stays in its line with its value", async () => {
    await create();
    siemens.setStart(tag("Receptura.Zmienna_1"), 5);
    await siemens.change(tag("Receptura.Zmienna_1"), { comment: "Opis" });
    expect(await siemens.setType("Receptura", member("Receptura", "Zmienna_1"), "Real")).toBe("");
    expect(tag("Receptura.Zmienna_1")).toBeUndefined();
    expect(names("Receptura")).toEqual(["Zmienna_1", "Zmienna_2", "Zmienna_3"]);
    expect(member("Receptura", "Zmienna_1").declared).toEqual({ type: "Real", start: "5.0", comment: "Opis" });
    // From Real to String the value has another meaning, but its text fits.
    await siemens.setType("Receptura", member("Receptura", "Zmienna_1"), "Time");
    expect(member("Receptura", "Zmienna_1").declared).toEqual({ type: "Time", comment: "Opis" });
    await siemens.setType("Receptura", member("Receptura", "Zmienna_1"), "Word");
    expect(tag("Receptura.Zmienna_1")).toMatchObject({ data_type: "word", comment: "Opis" });
    expect(names("Receptura")).toEqual(["Zmienna_1", "Zmienna_2", "Zmienna_3"]);
  });

  it("go to TIA Portal and into the file, and follow the name of the block", async () => {
    await create();
    await siemens.setType("Receptura", member("Receptura", "Zmienna_2"), "Array[0..9] of Real");
    expect(await siemens.rename("Receptura", member("Receptura", "Zmienna_2"), "Zmienna_3")).toContain("zajęta");
    expect(await siemens.rename("Receptura", member("Receptura", "Zmienna_2"), "Pomiary")).toBe("");
    expect(await siemens.changeBlock("db:Receptura", "Przepis", 50)).toBe("");
    expect(names("Przepis")).toEqual(["Zmienna_1", "Pomiary", "Zmienna_3"]);
    const sent = plc.tiaProject().programs[0]!.program.metadata;
    expect(JSON.parse(sent["tia:var:Przepis.Pomiary"]!)).toEqual({ type: "Array[0..9] of Real" });
    expect(sent["tia:order:Przepis"]).toBe("Zmienna_1\nPomiary\nZmienna_3");
    expect(Object.keys(sent).some((k) => k.includes("Receptura"))).toBe(false);
    await siemens.removeDb("Przepis");
    expect(Object.keys(notes()).some((k) => k.includes("Przepis"))).toBe(false);
  });

  it("keep a block that has nothing else", async () => {
    siemens.addBlock("DB", "Receptura", null, "");
    await siemens.addMember("Receptura");
    await siemens.setType("Receptura", member("Receptura", "Zmienna_1"), "DTL");
    expect(block("Receptura")).toBeDefined();
    await siemens.removeMember("Receptura", member("Receptura", "Zmienna_1"));
    expect(names("Receptura")).toEqual([]);
  });

  it("make a new counter retentive, as TIA Portal does", async () => {
    await create();
    await siemens.setType("Receptura", member("Receptura", "Zmienna_1"), "IEC_COUNTER");
    expect(member("Receptura", "Zmienna_1").declared!.siemens?.retain).toBe(true);
    await siemens.setMemberAccess("Receptura", member("Receptura", "Zmienna_1"), { retain: false });
    expect(member("Receptura", "Zmienna_1").declared).toEqual({ type: "IEC_COUNTER" });
  });

  it("cannot take a member away from a program", async () => {
    const used = member("Data_block_1", "Poziom_cm");
    expect(await siemens.setType("Data_block_1", used, "Real")).toContain("używają");
    expect(tag("Poziom_cm")).toBeDefined();
  });

  it("stand behind the registers of Data_block_1, also Bool", async () => {
    for (const type of ["Real", "Bool"]) {
      await siemens.addMember("Data_block_1");
      const last = siemens.members("Data_block_1").filter((m) => m.tag).at(-1)!;
      expect(await siemens.setType("Data_block_1", last, type)).toBe("");
    }
    await siemens.addMember("Data_block_1");
    const all = siemens.members("Data_block_1");
    expect(all.slice(-3).map((m) => m.declared?.type)).toEqual([undefined, "Real", "Bool"]);
    expect(new Set(names("Data_block_1")).size).toBe(all.length);
    await siemens.setMemberAccess("Data_block_1", all.at(-1)!, { retain: true });
    expect(siemens.members("Data_block_1").every((m) => accessOf(m.tag ?? m.declared!).retain)).toBe(true);
  });

  it("share Retain within a structure only", async () => {
    await create();
    await siemens.rename("Receptura", member("Receptura", "Zmienna_1"), "Grupa.A");
    await siemens.rename("Receptura", member("Receptura", "Zmienna_2"), "Grupa.B");
    await siemens.setType("Receptura", member("Receptura", "Grupa.B"), "Real");
    await siemens.setMemberAccess("Receptura", member("Receptura", "Grupa.B"), { retain: true });
    expect(siemens.members("Receptura").map((m) => accessOf(m.tag ?? m.declared!).retain)).toEqual([true, true, false]);
  });
});

describe("tags", () => {
  it("that nobody can reach can neither be written nor seen", async () => {
    await siemens.setAccess(tag("Reset"), { accessible: false });
    expect(accessOf(tag("Reset"))).toMatchObject({ accessible: false, writable: false, visible: false });
  });

  it("move between tables and stay when their table goes", async () => {
    siemens.addTable("Napedy");
    await siemens.setAccess(tag("Reset"), { table: "Napedy" });
    expect(siemens.tables).toEqual(["Napedy"]);
    await siemens.renameTable("Napedy", "Silniki");
    expect(tag("Reset").siemens?.table).toBe("Silniki");
    await siemens.removeTable("Silniki");
    expect(siemens.tables).toEqual([]);
    expect(tag("Reset")).toBeDefined();
  });

  it("values are read as their type writes them", () => {
    expect([parseValue("16#FF", "word"), parseValue("32768", "int"), parseValue("true", "bool")]).toEqual([255, null, 1]);
    expect([valueText(65531, "int"), valueText(65531, "u_int"), valueText(255, "word")]).toEqual(["-5", "65531", "16#00FF"]);
  });
});
