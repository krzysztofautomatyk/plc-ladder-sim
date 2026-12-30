/** Commands of the ladder editor on a real store with a refused backend. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Address, LadderElement, Rung } from "../../../shared/types";

// The events of the backend come from the same stand-in.
vi.mock("../../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../../shared/ipc/api")),
}));
vi.mock("../../../shared/ipc/api", () => ({
  api: new Proxy({}, { get: () => vi.fn(async () => ({ ok: false, error: "offline" })) }),
  listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn(),
}));

const c = (id: string, index = 0): LadderElement => ({ type: "contact_no", id, address: { area: "discrete", index } });
const q = (id: string): LadderElement => ({ type: "coil", id, address: { area: "coil", index: 0 } });
const ton = (id: string, timer_index: number): LadderElement => ({
  type: "ton", id, preset_ms: 1000, timer_index, done_address: null,
});
const rung = (id: string, ...elements: LadderElement[]): Rung => ({
  id, comment: id, enabled: true, elements, or_branches: [],
});

async function open(...rungs: Rung[]) {
  const { plc } = await import("../../../shared/stores/plc.svelte");
  const { ladder } = await import("./ladderEditing.svelte");
  // Only the open program, so the numbers of the sample project do not count.
  plc.programs = plc.programs.filter((p) => p.id === plc.activeProgramId || p.kind === "main");
  for (const p of plc.programs) p.program = { ...p.program, rungs: [] };
  plc.program = { ...plc.program, rungs, metadata: {} };
  plc.selectedRungId = rungs[0]?.id ?? null;
  const ids = () => plc.program.rungs.map((r) => r.elements.map((e) => e.id).join(" "));
  const shape = () => plc.program.rungs.map((r) => r.elements.map((e) => e.type).join(" "));
  const all = () => plc.program.rungs.flatMap((r) => r.elements) as LadderElement[];
  return { plc, ladder, ids, shape, all };
}

beforeEach(() => vi.resetModules());

describe("clipboard", () => {
  it("cuts and pastes after the selection, also into another network", async () => {
    const { ladder, ids, shape } = await open(rung("r", c("a"), c("b"), q("q")), rung("s", c("x"), c("y")));
    ladder.select("a");
    ladder.cut();
    expect(ids()).toEqual(["b q", "x y"]);
    ladder.select("x");
    ladder.paste();
    expect(shape()[1]).toBe("contact_no contact_no contact_no");
    expect(ids()[1]).toMatch(/^x \S+ y$/);
    expect(ladder.selection).toHaveLength(1);
  });

  it("gives copies new ids and free timer numbers, and says so", async () => {
    const { plc, ladder, all } = await open(rung("r", ton("t", 0), ton("u", 2)));
    ladder.select("t");
    ladder.copy();
    ladder.paste();
    ladder.paste();
    const timers = all().flatMap((e) => ("timer_index" in e ? [e.timer_index] : []));
    expect(timers.toSorted()).toEqual([0, 1, 2, 3]);
    expect(new Set(all().map((e) => e.id)).size).toBe(4);
    expect(plc.message).toContain("nowe numery: T0 → T3");
  });

  it("keeps the number of a timer that was cut", async () => {
    const { ladder, all } = await open(rung("r", c("a"), ton("t", 5)));
    ladder.select("t");
    ladder.cut();
    ladder.paste();
    expect(all().at(-1)).toMatchObject({ type: "ton", timer_index: 5 });
  });

  it("avoids numbers of the other programs, which share the engine", async () => {
    const { plc, ladder, all } = await open(rung("r", c("a")));
    plc.mainProgram.program = { ...plc.mainProgram.program, rungs: [rung("m", ton("mt", 0))] };
    ladder.insert("ton");
    expect(all().at(-1)).toMatchObject({ type: "ton", timer_index: 1 });
  });

  it("copies whole networks with their labels and pastes them below", async () => {
    const { plc, ladder } = await open(rung("r", c("a")), rung("s", c("x")));
    plc.setElementLabel("a", "START");
    ladder.selectNetwork("r");
    ladder.copy();
    ladder.paste();
    const [, copy, last] = plc.program.rungs;
    expect([plc.program.rungs.length, copy!.comment, last!.id]).toEqual([3, "r", "s"]);
    expect(plc.labelFor(copy!.elements[0]!.id)).toBe("START");
    expect(ladder.networks).toEqual([copy!.id]);
  });

  it("changes nothing in simulation mode", async () => {
    const { ladder, ids } = await open(rung("r", c("a")));
    ladder.select("a");
    ladder.copy();
    ladder.readOnly = true;
    ladder.paste();
    ladder.remove();
    ladder.insert("coil");
    expect(ids()).toEqual(["a"]);
  });
});

describe("selection", () => {
  it("adds with Shift, and forgets elements that are gone", async () => {
    const { plc, ladder } = await open(rung("r", c("a"), c("b")));
    ladder.select("a");
    ladder.select("b", "toggle");
    expect(ladder.selection).toEqual(["a", "b"]);
    plc.program = { ...plc.program, rungs: [rung("r", c("b"))] };
    expect(ladder.selection).toEqual(["b"]);
  });

  it("does not delete a network that is only the target of the next instruction", async () => {
    const { ladder, ids } = await open(rung("r", c("a")), rung("s", c("x")));
    ladder.target("s");
    ladder.remove();
    expect(ids()).toEqual(["a", "x"]);
    ladder.selectNetwork("s");
    ladder.remove();
    expect(ids()).toEqual(["a"]);
  });

  it("selects the network first and all networks when asked again", async () => {
    const { ladder } = await open(rung("r", c("a"), q("q")), rung("s", c("x")));
    ladder.selectAll();
    expect(ladder.selection).toEqual(["a", "q"]);
    ladder.selectAll();
    expect(ladder.networks).toEqual(["r", "s"]);
  });
});

describe("inserting", () => {
  it("puts an instruction after the selected element and asks for its address", async () => {
    const { ladder, ids } = await open(rung("r", c("a"), c("b"), q("q")));
    ladder.select("a");
    ladder.insert("contact_nc");
    const id = ladder.selection[0]!;
    expect(ids()).toEqual([`a ${id} b q`]);
    expect(ladder.inline).toEqual({ elementId: id, field: "address" });
    expect(ladder.commitInline("zzz")).toContain("zzz");
    expect(ladder.inline).not.toBeNull();
    expect(ladder.commitInline("I5")).toBeNull();
    expect(ladder.element(id)).toMatchObject({ type: "contact_nc", address: { area: "discrete", index: 5 } });
    expect(ladder.inline).toBeNull();
  });

  it("sends coils to the output rail and starts a network when there is none", async () => {
    const { ladder, shape } = await open();
    ladder.insert("coil");
    ladder.insert("contact_no");
    expect(shape()).toEqual(["contact_no coil"]);
  });

  it("opens a branch around the first contact when nothing is selected", async () => {
    const { ladder, shape } = await open(rung("r", c("a"), q("q")));
    ladder.addBranch();
    expect(shape()).toEqual(["parallel coil"]);
  });
});

describe("a click in the toolbar", () => {
  it("changes the chosen element into another of its kind and keeps its address", async () => {
    const { ladder, shape, all } = await open(rung("r", c("a", 7), c("b"), q("q")));
    ladder.select("a");
    ladder.pick("contact_nc");
    expect(shape()).toEqual(["contact_nc contact_no coil"]);
    expect(all()[0]).toMatchObject({ id: "a", address: { index: 7 } });
    expect(ladder.selection).toEqual(["a"]);
    ladder.select("q");
    ladder.pick("coil_set");
    expect(shape()).toEqual(["contact_nc contact_no coil_set"]);
  });

  it("puts in a new one when nothing is chosen, or something of another kind", async () => {
    const { ladder, shape } = await open(rung("r", c("a"), q("q")));
    ladder.pick("contact_nc");
    expect(shape()).toEqual(["contact_no contact_nc coil"]);
    ladder.select("a");
    ladder.pick("ton");
    expect(shape()).toEqual(["contact_no ton contact_nc coil"]);
    ladder.select("a");
    ladder.pick("contact_no");
    expect(shape()).toEqual(["contact_no contact_no ton contact_nc coil"]);
  });

  it("goes on behind the element that was just put in, until one clicks it", async () => {
    const { ladder, shape } = await open(rung("r", q("q")));
    ladder.pick("contact_no");
    ladder.pick("contact_nc");
    expect(shape()).toEqual(["contact_no contact_nc coil"]);
    const id = ladder.selection[0]!;
    expect(ladder.fresh).toBe(id);
    ladder.select(id);
    expect(ladder.fresh).toBe("");
    ladder.pick("contact_rising");
    expect(shape()).toEqual(["contact_no contact_rising coil"]);
  });

  it("and the red cross removes one element, but not in the simulation", async () => {
    const { ladder, ids } = await open(rung("r", c("a"), c("b"), q("q")));
    ladder.select("a");
    ladder.removeOne("b");
    expect(ids()).toEqual(["a q"]);
    ladder.readOnly = true;
    ladder.removeOne("a");
    expect(ids()).toEqual(["a q"]);
  });
});

describe("networks", () => {
  it("adds above and below and moves", async () => {
    const { plc, ladder } = await open(rung("r", c("a")), rung("s", c("x")));
    ladder.addNetwork("above", "s");
    ladder.addNetwork("below", "s");
    const order = () => plc.program.rungs.map((r) => (r.id.length === 1 ? r.id : "+")).join("");
    expect(order()).toBe("r+s+");
    ladder.selectNetwork("r");
    ladder.moveNetworks("up");
    expect(order()).toBe("r+s+");
    ladder.moveNetworks("down");
    expect(order()).toBe("+rs+");
    ladder.selectNetwork("s", "toggle");
    ladder.moveNetworks("down");
    expect(order()).toBe("++rs");
    ladder.moveNetworks("down");
    expect(order()).toBe("++rs");
  });
});

describe("dropping", () => {
  const key = (slot: object) => JSON.stringify(slot);
  const drag = { ids: ["a"], kind: null, label: "", coil: false, group: false };

  it("moves, and copies with the modifier key", async () => {
    const { ladder, ids } = await open(rung("r", c("a"), c("b")), rung("s", c("x")));
    ladder.drop(key({ rungId: "s", kind: "series", index: 1 }), true, drag);
    expect(ids()[0]).toBe("a b");
    expect(ids()[1]).toMatch(/^x \S+$/);
    ladder.drop(key({ rungId: "r", kind: "series", index: 2 }), false, drag);
    expect(ids()[0]).toBe("b a");
    expect(ladder.selection).toEqual(["a"]);
  });

  it("inserts an instruction from the toolbar where it was dropped", async () => {
    const { ladder, shape } = await open(rung("r", c("a"), c("b")));
    ladder.drop(key({ rungId: "r", kind: "series", index: 1 }), false, { ...drag, ids: [], kind: "ton" });
    expect(shape()).toEqual(["contact_no ton contact_no"]);
  });
});

describe("typing from one value to the next", () => {
  it("goes with Tab through the network and back", async () => {
    const { ladder, all } = await open(rung("r", c("a"), ton("t", 0), q("q")));
    ladder.startInline("a", "address");
    ladder.commitInline("I3", 1);
    expect(ladder.inline).toEqual({ elementId: "t", field: "preset_ms" });
    expect(ladder.selection).toEqual(["t"]);
    ladder.commitInline("5s", -1);
    expect(ladder.inline).toEqual({ elementId: "a", field: "address" });
    ladder.startInline("q", "address");
    ladder.commitInline("Q2", 1);
    expect(ladder.inline).toBeNull();
    expect(all()).toMatchObject([{ address: { index: 3 } }, { preset_ms: 5000 }, { address: { index: 2 } }]);
  });
});

describe("the Watch table from the diagram", () => {
  const items = (plc: Awaited<ReturnType<typeof open>>["plc"]) =>
    plc.currentWatchTable!.sections.map((s) => [s.name, ...s.items.map((i) => i.address)]);

  it("takes every signal of a timer once and shows the panel", async () => {
    const { plc, ladder } = await open(rung("r", c("a", 1), c("b", 1), { ...ton("t", 3), done_address: { area: "memory_bit", index: 7 } } as LadderElement));
    plc.watchTables = [];
    plc.setWatchDock("hidden", true);
    ladder.selectAll();
    ladder.addToWatch();
    expect(items(plc)).toEqual([["Sekcja 1", "I1", "TV3", "T3", "M7"]]);
    expect(plc.watchDock).toBe("docked");
    ladder.addToWatch();
    expect(items(plc)[0]).toHaveLength(5);
    expect(plc.message).toContain("już są");
  });

  it("puts them in their own section next to the user's ones, or where they were dropped", async () => {
    const { plc, ladder } = await open(rung("r", c("a", 1), c("b", 2), c("d", 3)));
    plc.watchTables = [];
    plc.openWatchTable();
    const table = plc.currentWatchTable!;
    plc.addWatchItem(table.id, table.sections[0]!.id, "Q9");
    ladder.select("a");
    ladder.addToWatch();
    ladder.select("b");
    ladder.addToWatch();
    ladder.select("d");
    ladder.addToWatch(plc.currentWatchTable!.sections[0]!.id);
    expect(items(plc)).toEqual([["Sekcja 1", "Q9", "I3"], ["Z drabinki", "I1", "I2"]]);
  });

  it("takes whole networks, also in the simulation", async () => {
    const { plc, ladder } = await open(rung("r", c("a", 1)), rung("s", c("b", 2), q("q")));
    plc.watchTables = [];
    ladder.readOnly = true;
    ladder.selectNetwork("s");
    ladder.addToWatch();
    expect(items(plc)).toEqual([["Sekcja 1", "I2", "Q0"]]);
  });
});

describe("larger commands", () => {
  const at = (area: "coil" | "discrete" | "memory_bit", index: number) => ({ area, index });

  it("replace an address in all programs and in Watch at once", async () => {
    const { plc, ladder, all } = await open(rung("r", c("a", 3), q("q")));
    const { planReplace } = await import("../../../shared/ladder/address/addressReplace");
    plc.mainProgram.program = { ...plc.mainProgram.program, rungs: [rung("m", c("mc", 3))] };
    plc.watchTables = [];
    plc.symbols = [];
    ladder.select("a");
    ladder.addToWatch();
    ladder.openDialog("replace");
    expect(ladder.firstAddress).toBe("I3");
    const plan = planReplace(plc.programs, at("discrete", 3), at("discrete", 5), {}, [], plc.memoryConfig);
    ladder.replaceAddress(plan, at("discrete", 3), at("discrete", 5), true, true);
    expect(all()[0]).toMatchObject({ address: { index: 5 } });
    expect(plc.mainProgram.program.rungs[0]!.elements[0]).toMatchObject({ address: { index: 5 } });
    expect(plc.currentWatchTable!.sections[0]!.items.map((i) => i.address)).toEqual(["I5"]);
    expect(plc.message).toBe("Zamieniono I3 na I5: 2 miejsca");
    expect(ladder.dialog).toBeNull();
  });

  it("put copies below their original", async () => {
    const { plc, ladder } = await open(rung("r", c("a"), q("q")), rung("s", c("x")));
    const { planCopies } = await import("../../../shared/ladder/shiftedCopies");
    ladder.select("a");
    const source = { rungs: ladder.sourceNetworks(), labels: {} };
    const steps = { "discrete:0": 1, "coil:0": 1 };
    ladder.insertCopies(planCopies(source, 2, steps, false, plc.programs, [], plc.memoryConfig));
    expect(plc.program.rungs.map((r) => r.comment)).toEqual(["r", "r (2)", "r (3)", "s"]);
    expect(ladder.networks).toHaveLength(2);
  });

  it("do not open in the simulation", async () => {
    const { ladder } = await open(rung("r", c("a")));
    ladder.readOnly = true;
    ladder.openDialog("templates");
    expect(ladder.dialog).toBeNull();
  });
});

describe("why is it off", () => {
  const net = (id: string, from: Address, to: Address): Rung =>
    rung(id, { type: "contact_no", id: `${id}-c`, address: from }, { type: "coil", id: `${id}-q`, address: to });
  const m1: Address = { area: "memory_bit", index: 1 };
  const nets = () => [
    net("r", m1, { area: "coil", index: 0 }),
    net("s", { area: "discrete", index: 5 }, m1),
  ];

  it("asks about the coil of the current network and goes to where the bit is set, and back", async () => {
    const { plc, ladder } = await open(...nets());
    ladder.askWhy();
    expect(ladder.why?.elementId).toBe("r-q");
    expect([...ladder.blocking]).toEqual(["r-c"]);
    const step = ladder.why!.steps[0]!;
    ladder.followWhy("places" in step ? step.places[0]! : (null as never));
    expect([ladder.why?.elementId, plc.selectedRungId, ...ladder.selection]).toEqual(["s-q", "s", "s-q"]);
    expect([...ladder.blocking]).toEqual(["s-c"]);
    ladder.backWhy();
    expect([ladder.why?.elementId, ladder.canGoBack]).toEqual(["r-q", false]);
  });

  it("follows the selection while it is open, and works in the simulation", async () => {
    const { ladder } = await open(...nets());
    ladder.readOnly = true;
    ladder.askWhy("r-q");
    ladder.select("s-q");
    expect(ladder.why?.elementId).toBe("s-q");
    ladder.closeWhy();
    ladder.select("r-q");
    expect(ladder.why).toBeNull();
  });
});
