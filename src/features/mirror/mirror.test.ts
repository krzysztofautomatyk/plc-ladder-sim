import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorDevice, MirrorIndex, MirrorItem, MirrorPart } from "../../shared/types/mirror";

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

const loads = vi.hoisted(() => ({ index: vi.fn(), item: vi.fn(), calls: vi.fn(), uses: vi.fn() }));
vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, tiaMirrorIndex: loads.index, tiaMirrorItem: loads.item, tiaMirrorCalls: loads.calls, tiaMirrorUses: loads.uses, saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })) } };
});

import { plc } from "../../shared/stores/plc.svelte";
import { pieces } from "../step7/text/codeText";
import { addressText, deviceFacts, titleOf, topology } from "./hardware/hardware";
import { areasOf } from "./hardware/pictures.svelte";
import { intoCall, outOfCall, touches } from "./blocks/operands";
import { MIRROR, mirror, reasonOf } from "./mirror.svelte";

describe("devices", () => {
  const facts = INDEX.devices!.map(deviceFacts);

  it("have a model, an address and a kind", () => {
    expect(facts[0]).toMatchObject({ kind: "plc", model: "CPU 1517F", order: "6ES7 517/V2.9" });
    expect(facts[1]).toMatchObject({ kind: "io", model: "IM 155-6 PN ST", belongsTo: ["PN IO"] });
    expect(facts[1]!.nodes[0]!.address).toBe("10.0.0.2");
    expect(addressText({ io: "Input", start: 4, bits: 16 })).toBe("I4.0 – I5.7");
    expect(addressText({ io: "Output", start: 1, bits: 4 })).toBe("Q1.0 – Q1.3");
    expect(addressText({ io: "Input", start: 20, bits: 64 }, true)).toBe("IW20 – IW26");
    expect(addressText({ io: "Diagnosis", start: -1, bits: 0 })).toBe("");
  });

  it("are shown with their type, also panels and those of a GSD file", () => {
    const with_ = (type: string, name = "AS17") =>
      deviceFacts({ name, type: "", group: "", comment: "", items: [{ name, type, position: 0, class: "None", builtIn: false }] });
    expect(titleOf(facts[0]!)).toBe("PLC [CPU 1517F]");
    expect(titleOf(with_("OrderNumber:6AV2 124-0QC02-0AX0/17.0.0.0"))).toBe("AS17 [TP1500 Comfort]");
    const box = with_("GSD:GSDML-X.XML/DAP/LOCC-Box-Net", "JC1");
    expect([titleOf(box), box.picture]).toEqual(["JC1 [LOCC-Box-Net]", "GSD:GSDML-X.XML/DAP/LOCC-Box-Net"]);
    // The network of a panel is in a card beside it, as TIA Portal lists them.
    const card = { ...INDEX.devices![1]!.items[1]!, name: "AS17.IE_CP_1", type: "", typeName: undefined, class: "None" };
    const panel = { name: "AS17", type: "OrderNumber:6AV2 124-0QC02-0AX0/17.0.0.0", position: 0, class: "None", builtIn: false };
    const whole = deviceFacts({ name: "AS17", type: "", group: "", comment: "", items: [panel, card] });
    expect([titleOf(whole), whole.nodes.length]).toEqual(["AS17 [TP1500 Comfort]", 1]);
    // An unknown one keeps its order number.
    expect(titleOf(with_("OrderNumber:6XX1 000/V1"))).toBe("AS17 [6XX1 000/V1]");
  });

  it("have bitmaps that are drawn in lines of one colour", () => {
    const pixels = btoa(String.fromCharCode(255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 255, 0, 0, 255));
    expect(areasOf({ width: 2, height: 2, pixels })).toEqual([
      { fill: "#ff0000", d: "M0 0h2v1h-2zM1 1h1v1h-1z" },
      { fill: "#0000ff", d: "M0 1h1v1h-1z" },
    ]);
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
    loads.calls.mockReset().mockResolvedValue({ ok: true, data: [{ from: 1, network: 1, part: 9, to: 2 }] });
    loads.uses.mockReset().mockResolvedValue({ ok: true, data: [{ item: 1, network: 3, access: "W", at: "Coil" }] });
    await plc.newProject("Moj", "siemens");
    mirror.take("a".repeat(32), INDEX);
  });

  it("opens no program by itself and stays with its project", async () => {
    expect(plc.view).toBe("mirror");
    expect(mirror.tabs.map((t) => t.label)).toEqual(["Devices & networks"]);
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
    expect(mirror.active).toBe("net");
    mirror.close("net");
    expect(plc.view).toBe("none");
  });

  it("goes back and forward like a browser", () => {
    mirror.goTo("Main");
    mirror.goTo("Silnik");
    mirror.open({ key: "net", label: "Devices & networks" });
    mirror.travel(true);
    expect(mirror.active).toBe("item:2");
    mirror.travel(true);
    expect(mirror.active).toBe("item:1");
    mirror.travel(false);
    expect([mirror.active, mirror.future.length]).toEqual(["item:2", 1]);
    // A new way ends the old one.
    mirror.openDevice("A");
    expect(mirror.future).toEqual([]);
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

describe("a marked variable", () => {
  const CALL: MirrorPart = { id: 9, name: "Silnik", call: "FB", reads: { Dane: '"DB".Motor' }, writes: { "Praca ok": ["#wynik"] } };

  it("is the same one, a part of it or the whole around it", () => {
    expect(touches('"DB".A.x', '"DB".A')).toBe(true);
    expect(touches('"DB".A', '"DB".A[3].x')).toBe(true);
    expect(touches('"DB".AB', '"DB".A')).toBe(false);
    expect(touches("", "#a")).toBe(false);
  });

  it("becomes the parameter in the block that is called, and back", () => {
    expect(intoCall(CALL, '"DB".Motor.Start')).toBe("#Dane.Start");
    expect(outOfCall(CALL, "#Dane.Start")).toBe('"DB".Motor.Start');
    expect(intoCall(CALL, "#wynik")).toBe('#"Praca ok"');
    expect(outOfCall(CALL, '#"Praca ok"')).toBe("#wynik");
    // What is not wired: a global one stays, a local one ends here.
    expect(intoCall(CALL, '"DB2".x')).toBe('"DB2".x');
    expect(intoCall(CALL, "#inna")).toBe("");
    expect(outOfCall(CALL, "#wewn")).toBe("");
  });

  it("goes along down into a block and up again, with the way", async () => {
    const graph = { parts: [CALL], wires: [] };
    loads.index.mockResolvedValue({ ok: true, data: INDEX });
    loads.item.mockReset().mockImplementation(async (_id: string, id: number) => ({
      ok: true,
      data: { ...ITEMS[id - 1], body: { title: "", comment: "", facts: {}, sections: [], networks: id === 1 ? [{ title: "", comment: "", language: "FBD", graph }] : [] } },
    }));
    loads.calls.mockResolvedValue({ ok: true, data: [{ from: 1, network: 1, part: 9, to: 2 }] });
    loads.uses.mockResolvedValue({ ok: true, data: [{ item: 1, network: 3, access: "W", at: "Coil" }] });
    await plc.newProject("Droga", "siemens");
    mirror.take("d".repeat(32), INDEX);
    await vi.waitFor(() => expect(mirror.calls).toHaveLength(1));
    mirror.select('"DB".Motor.Start');
    await vi.waitFor(() => expect(mirror.uses).toHaveLength(1));
    await mirror.enter(mirror.calls[0]!);
    expect([mirror.current, mirror.selected]).toEqual([2, "#Dane.Start"]);
    expect(mirror.way).toEqual([{ item: 1, network: 1, part: 9 }]);
    await mirror.leave();
    expect([mirror.current, mirror.selected, mirror.way.length]).toEqual([1, '"DB".Motor.Start', 0]);
    expect(mirror.goal).toEqual({ item: 1, network: 1 });
    // The same variable again: nothing is marked.
    mirror.select('"DB".Motor.Start');
    expect([mirror.selected, mirror.uses]).toEqual(["", null]);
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
