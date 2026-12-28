import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorDevice, MirrorIndex, MirrorItem } from "./types";

const io = (name: string, address: string, cables: [string, string][]): MirrorDevice => ({
  name,
  type: "System:Device.ET200SP",
  group: "",
  comment: "",
  items: [
    { name: "Rack_0", type: "System:Rack", position: 0, class: "None", builtIn: false },
    {
      name,
      type: "OrderNumber:6ES7 155-6AU00/V3.3",
      typeName: "IM 155-6 PN ST",
      position: 0,
      class: "HM",
      builtIn: false,
      items: [
        {
          name: "PN",
          type: "",
          typeName: "[NoText]",
          position: 1,
          class: "None",
          builtIn: true,
          net: { type: "Ethernet", mode: "IoDevice", nodes: [{ name: "IE1", subnet: "PN_1", address, mask: "", router: "", pnName: name }], controls: [], belongsTo: ["PN IO"] },
          items: [{ name: "Port_1", type: "", position: 1, class: "None", builtIn: true, cables }],
        },
      ],
    },
  ],
});

const ITEMS: MirrorItem[] = [
  { id: 1, kind: "block", name: "Main", group: "", class: "OB", number: 1, language: "FBD" },
  { id: 2, kind: "block", name: "Silnik", group: "Napędy", class: "FB", number: 7, language: "SCL" },
  { id: 3, kind: "type", name: "Dane", group: "", number: 0 },
];
const INDEX: MirrorIndex = {
  name: "Linia",
  path: "",
  readAt: "",
  subnets: [{ name: "PN_1", type: "Ethernet", ioSystems: [] }],
  devices: [
    { ...io("PLC", "10.0.0.1", [["A", "Port_1"]]), items: [{ name: "PLC", type: "OrderNumber:6ES7 517/V2.9", typeName: "CPU 1517F", position: 1, class: "CPU", builtIn: false, software: "PlcSoftware", items: io("PLC", "10.0.0.1", [["A", "Port_1"]]).items[1]!.items }] },
    io("A", "10.0.0.2", [["PLC", "Port_1"], ["B", "Port_1"], ["C", "Port_1"]]),
    io("B", "10.0.0.3", [["A", "Port_1"], ["C", "Port_1"]]),
    io("C", "10.0.0.4", [["A", "Port_1"], ["B", "Port_1"]]),
    io("D", "10.0.0.5", []),
  ],
  cpus: [{ name: "PLC", type: "CPU 1517F", order: "", items: ITEMS, messages: null }],
};

const loads = vi.hoisted(() => ({ index: vi.fn(), item: vi.fn() }));
vi.mock("../../shared/lib/api", async (original) => {
  const real = await original<typeof import("../../shared/lib/api")>();
  return { ...real, api: { ...real.api, tiaMirrorIndex: loads.index, tiaMirrorItem: loads.item, saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })) } };
});

import { plc } from "../../shared/stores/plc.svelte";
import { pieces } from "./codeText";
import { addressText, deviceFacts, topology } from "./hardware";
import { MIRROR, mirror, reasonOf } from "./mirror.svelte";

describe("devices", () => {
  const facts = INDEX.devices!.map(deviceFacts);

  it("have a model, an address and a kind", () => {
    expect(facts[0]).toMatchObject({ kind: "plc", model: "CPU 1517F", order: "6ES7 517/V2.9" });
    expect(facts[1]).toMatchObject({ kind: "io", model: "IM 155-6 PN ST", belongsTo: ["PN IO"] });
    expect(facts[1]!.nodes[0]!.address).toBe("10.0.0.2");
    expect(addressText({ io: "Input", start: 4, bits: 16 })).toBe("I 4…5");
    expect(addressText({ io: "Diagnosis", start: -1, bits: 0 })).toBe("");
  });

  it("hang on the controller; a ring is closed by one more cable", () => {
    const plan = topology(facts);
    const x = Object.fromEntries(plan.nodes.map((n) => [n.facts.name, n.x]));
    expect(x.PLC).toBe(0);
    expect(x.A).toBeGreaterThan(0);
    expect(x.B).toBe(x.C);
    expect(plan.edges.map((e) => e.extra)).toEqual([false, false, false, true]);
    expect(plan.alone.map((d) => d.name)).toEqual(["D"]);
    expect(new Set(plan.nodes.map((n) => `${n.x}:${n.y}`)).size).toBe(4);
  });
});

describe("an imported project", () => {
  beforeEach(async () => {
    loads.index.mockReset().mockResolvedValue({ ok: true, data: INDEX });
    loads.item.mockReset().mockResolvedValue({ ok: true, data: { ...ITEMS[0], body: { title: "T", comment: "", facts: {}, sections: [], networks: [] } } });
    await plc.newProject("Moj", "siemens");
    mirror.take("a".repeat(32), INDEX);
  });

  it("opens at OB1 and stays with its project", async () => {
    expect(plc.view).toBe("mirror");
    expect(mirror.tabs.map((t) => t.label)).toEqual(["Main [OB1]"]);
    expect(mirror.id).toBe("a".repeat(32));
    expect(JSON.stringify(plc.buildProjectFile())).toContain(`"${MIRROR}":"${"a".repeat(32)}"`);
    // Another project has none.
    await plc.newProject("Inny", "siemens");
    await mirror.follow(mirror.id);
    expect([mirror.id, mirror.index, mirror.tabs.length]).toEqual(["", null, 0]);
  });

  it("goes from a call to its block, and loads each block once", async () => {
    expect(mirror.goTo('"silnik"')).toBe(true);
    expect(mirror.goTo("Nieznany")).toBe(false);
    expect(mirror.active).toBe("item:2");
    await Promise.all([mirror.load(1), mirror.load(1)]);
    expect(loads.item).toHaveBeenCalledTimes(1);
    expect(mirror.item(1)?.body?.title).toBe("T");
    mirror.close("item:2");
    expect(mirror.active).toBe("item:1");
    mirror.close("item:1");
    expect(plc.view).toBe("ladder");
  });

  it("says when its data are not on this computer", async () => {
    loads.index.mockResolvedValue({ ok: false, error: "NO_MIRROR: gone" });
    await mirror.follow("b".repeat(32));
    expect(mirror.index).toBeNull();
    expect(mirror.error).toContain("Zaimportuj");
  });

  it("is not lost when a program is fetched for editing", async () => {
    const program = plc.tiaProject();
    for (const p of program.programs) delete p.program.metadata[MIRROR];
    expect(await plc.replaceFromTia(program)).toBeNull();
    expect(mirror.id).toBe("a".repeat(32));
  });
});

it("a refused block says what to do", () => {
  const refused = (error: string, language = "FBD") => reasonOf({ ...ITEMS[0]!, language, error });
  expect(refused("Error…\n\nInconsistent blocks cannot be exported.")).toContain("nie jest skompilowany");
  expect(refused("Inconsistent blocks cannot be exported.", "F_FBD")).toContain("hasł");
  expect(refused("The export of block 'X' is not permitted.")).toContain("chroniony");
  expect(refused("Error\n\nSomething else")).toBe("Something else");
});

it("SCL and STL get colours without losing a character", () => {
  const text = "IF #a.\"b c\" > 16#FF THEN // uwaga 'x'\n  \"DB\".Czas := T#5s; (* dwa\nwiersze *)\nEND_IF;";
  const all = pieces(text);
  expect(all.map((p) => p.text).join("")).toBe(text);
  expect(all.filter((p) => p.kind === "word").map((p) => p.text)).toEqual(["IF", "THEN", "END_IF"]);
  expect(all.filter((p) => p.kind === "comment")).toHaveLength(2);
  expect(all.filter((p) => p.kind === "number").map((p) => p.text)).toEqual(["16#FF", "T#5s"]);
});
