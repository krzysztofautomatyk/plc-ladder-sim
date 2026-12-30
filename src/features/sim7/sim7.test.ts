import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorGraph } from "../../shared/types/mirror";
import type { S7Probe, S7Status } from "../../shared/types/s7";

const calls = vi.hoisted(() => ({ load: vi.fn(), status: vi.fn(), control: vi.fn(), read: vi.fn(), write: vi.fn(), force: vi.fn(), probes: vi.fn(), live: vi.fn(), settings: vi.fn(), notes: vi.fn() }));
vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  return {
    ...real,
    api: {
      ...real.api, s7Load: calls.load, s7Status: calls.status, s7Control: calls.control, s7Read: calls.read, s7Write: calls.write,
      s7Force: calls.force, s7Probes: calls.probes, s7Live: calls.live, s7Settings: calls.settings, s7Notes: calls.notes,
      s7Unload: vi.fn(async () => ({ ok: true, data: null })),
    },
  };
});
import { plc } from "../../shared/stores/plc.svelte";
import { layoutGraph } from "../step7/ladfbd/graphLayout";
import { besideLines, netOf, pinKey, sortValues, within } from "./live";
import { s7 } from "./s7.svelte";
import { errorText, eventText } from "./words";

const probe = (p: Partial<S7Probe>): S7Probe => ({ net: 1, part: 0, pin: "", line: 0, col: 0, of: "", type: "Int", ...p });

describe("values of a block", () => {
  it("go to the pins and lines where they belong", () => {
    const nets = sortValues(
      [probe({ part: 5, pin: "IN1" }), probe({ part: 5, pin: "out" }), probe({ net: 2, line: 3, col: 4 }), probe({ of: "T1", part: 9, pin: "in" })],
      ["TRUE", null, "7", "FALSE"],
    );
    expect(netOf(nets, 1).pins).toEqual(new Map([[pinKey(5, "in1"), { value: "TRUE", type: "Int" }]]));
    expect(netOf(nets, 2).lines.get(3)).toEqual([{ col: 4, value: "7", type: "Int" }]);
    expect(netOf(nets, 1, "T1").pins.get("9|in")?.value).toBe("FALSE");
    expect(netOf(nets, 4).pins.size).toBe(0);
  });

  it("stand beside the line with the names from the text", () => {
    const text = '// first\n#sum := "Data"."my speed" + #sum;\n';
    const lines = new Map([[2, [{ col: 8, value: "3", type: "Int" }, { col: 28, value: "4", type: "Int" }, { col: 0, value: "7", type: "Int" }]]]);
    expect(besideLines(text, lines).map((l) => l.map((b) => `${b.short} = ${b.value}`))).toEqual([[], ["my speed = 3", "sum = 4", "sum = 7"], []]);
  });

  it("names a member of an instance by the instance", () => {
    expect(within("#speed", '"Motor_DB"')).toBe('"Motor_DB".speed');
    expect(within("#speed", "")).toBe("");
    expect(within('"Tag"', '"Motor_DB"')).toBe('"Tag"');
  });
});

describe("a network of a program that runs", () => {
  const graph: MirrorGraph = {
    parts: [{ id: 1, name: "A", card: 2, reads: { in1: '"a"', in2: '"b"' } }, { id: 2, name: "Coil", reads: { operand: '"q"' } }],
    wires: [[1, "out", 2, "in"]],
  };
  it("has room for the values, and wires that know where they begin", () => {
    const quiet = layoutGraph(graph);
    const live = layoutGraph(graph, false, undefined, true);
    expect(live.height).toBeGreaterThan(quiet.height);
    expect(live.wires.map((w) => [w.from, w.out])).toEqual([[1, "out"]]);
  });
});

describe("the store", () => {
  const status = (more: Partial<S7Status> = {}): S7Status => ({
    state: "stop", mirror: "", cpu: "PLC", scans: 0, nowMs: 0, clock: "", cycleMs: 10, speed: 1, pace: 0, scanUs: 0, scanUsMax: 0,
    events: [], forces: [], saved: false, notes: 0, blocks: 3, set: null, written: [], ...more,
  });
  const ok = <T>(data: T) => ({ ok: true, data });
  beforeEach(() => {
    Object.values(calls).forEach((c) => c.mockReset());
    calls.status.mockResolvedValue(ok(status()));
    calls.load.mockResolvedValue(ok(status()));
    calls.settings.mockImplementation(async (cycleMs: number, speed: number) => ok(status({ cycleMs, speed, blocks: 400 })));
    calls.notes.mockResolvedValue(ok([]));
    calls.live.mockResolvedValue(ok({ ways: [], chosen: 0, values: [] }));
    vi.stubGlobal("document", { visibilityState: "visible" });
    localStorage?.clear?.();
  });

  it("gives a big program a longer cycle and a small one the usual", async () => {
    await s7.load();
    expect(calls.settings).not.toHaveBeenCalled();
    expect([s7.on, s7.running]).toEqual([true, false]);
    calls.load.mockResolvedValue(ok(status({ blocks: 400 })));
    await s7.load();
    expect(calls.settings).toHaveBeenCalledWith(20, 1);
    await s7.unload();
    expect(s7.on).toBe(false);
  });

  it("asks for the block on the screen and for none after it is closed", async () => {
    calls.probes.mockResolvedValue(ok([probe({ part: 1, pin: "in" })]));
    calls.live.mockResolvedValue(ok({ ways: [{ caller: "Main", item: 1, network: 1, instance: '"I"' }], chosen: 0, values: ["TRUE"] }));
    await s7.load();
    await s7.look(7);
    await vi.waitFor(() => expect(s7.nets.get("1")?.pins.get("1|in")?.value).toBe("TRUE"));
    expect([calls.live.mock.lastCall, s7.instance]).toEqual([[7, 0], '"I"']);
    // Another block has taken its place before this one says goodbye.
    s7.leave(5);
    expect(calls.live.mock.lastCall).toEqual([7, 0]);
    s7.leave(7);
    await vi.waitFor(() => expect(calls.live.mock.lastCall).toEqual([null, 0]));
    expect(s7.nets.size).toBe(0);
    await s7.unload();
  });

  it("writes a forced variable by forcing it", async () => {
    calls.force.mockResolvedValue(ok(status()));
    calls.write.mockResolvedValue(ok(null));
    s7.values.set("a", { value: "1", type: "Int", forced: true });
    s7.values.set("b", { value: "1", type: "Int", forced: false });
    await s7.write("a", "2");
    await s7.write("b", "2");
    expect(calls.force).toHaveBeenCalledWith("a", "2");
    expect(calls.write).toHaveBeenCalledWith("b", "2");
  });

  it("says why a value was refused, in Polish", async () => {
    calls.write.mockResolvedValue({ ok: false, error: "S7_BAD_VALUE: abc" });
    expect(await s7.write("b", "abc")).toBe(false);
    expect(plc.message).toBe("Ta wartość nie pasuje do typu zmiennej: abc");
  });

  it("keeps a name for later while nothing is simulated", async () => {
    await s7.unload();
    expect(await s7.add('"DB".later')).toBe(true);
    s7.setSlider('"DB".later', [-10, 10]);
    expect([s7.list, s7.sliders]).toEqual([['"DB".later'], { '"DB".later': [-10, 10] }]);
    s7.remove('"DB".later');
    expect([s7.list, s7.sliders]).toEqual([[], {}]);
  });
  it("puts only known variables on the list", async () => {
    await s7.load();
    calls.read.mockResolvedValue(ok([null]));
    expect(await s7.add('"Nobody"')).toBe(false);
    calls.read.mockResolvedValue(ok([{ value: "5", type: "Int", forced: false }]));
    expect(await s7.add(' "DB".x ')).toBe(true);
    expect(s7.list).toEqual(['"DB".x']);
    s7.remove('"DB".x');
    expect(s7.list).toEqual([]);
  });
});

describe("words", () => {
  it("name errors and events", () => {
    expect(errorText("S7_FAULT: restart")).toContain("Zrób restart");
    expect(errorText("else")).toBe("else");
    const e = { kind: "index", text: "[4] 1..3", block: "", item: 0, network: 0, line: 0, at_ms: 0, stopped: true, times: 1 };
    expect(eventText(e)).toBe("Indeks tablicy poza zakresem ([4] 1..3)");
  });
});
