/** The button that sets many variables: what its panel says, and when it writes nothing. */
import { beforeEach, describe, expect, it, vi } from "vitest";
const calls = vi.hoisted(() => ({ apply: vi.fn(), back: vi.fn(), approved: vi.fn(), plant: vi.fn(), status: vi.fn() }));
vi.mock("../../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, s7ApplySet: calls.apply, s7SetBack: calls.back, s7SetApproved: calls.approved, s7Plant: calls.plant, s7Status: calls.status } };
});
import { dialogs } from "../../../shared/stores/dialogs.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import { parsePlan, type PlantPlan, type PlantSet } from "../../sim7/plant";
import {
  asProposals,
  closed,
  equal,
  rowOf,
  safetyOf,
  setWrong,
  stops,
  withSet,
  type Now,
} from "../../sim7/sets";
import { s7 } from "../../sim7/s7.svelte";
import { scene } from "../../sim7/scene.svelte";
import type { S7Signal, S7Status } from "../../../shared/types/s7";
import { sets } from "./sets.svelte";
import { signs } from "../drawing/signs.svelte";

const signal = (more: Partial<S7Signal>) => ({ name: '"A"', second: "", address: "%I0.0", safety: "", what: "", ...more }) as S7Signal;
const set: PlantSet = { id: "a", name: "Automat", values: [{ to: '"D".x', value: "1" }] };
const now = (value: string, more: Partial<Now> = {}, forced = false): Now => ({ on: true, reading: { value, type: "Bool", forced }, problems: [], done: null, scans: 10, ...more });

describe("a row of a set", () => {
  const row = (n: Now) => rowOf(set, set.values![0]!, n);
  it("says what a click would do", () => {
    expect(row(now("FALSE"))).toBe("changes");
    expect(row(now("TRUE"))).toBe("same");
    expect(row(now("FALSE", {}, true))).toBe("forced");
    expect(row(now("", { reading: null }))).toBe("missing");
    expect(row(now("", { reading: undefined }))).toBe("unknown");
    expect(row(now("TRUE", { on: false }))).toBe("unknown");
    const told = (kind: "value" | "driven" | "twice") => now("FALSE", { problems: [{ kind, place: 'a: "D".x', text: "" }] });
    expect([row(told("value")), row(told("driven")), row(told("twice"))]).toEqual(["value", "driven", "twice"]);
    expect(["missing", "value", "forced", "twice", "changes", "driven"].map((s) => stops(s as never))).toEqual([true, true, true, true, false, false]);
  });

  it("waits for some scans before it says that a value is gone", () => {
    const done = { id: "a", after: new Map([['"D".x', "TRUE"]]), scans: 10 };
    expect(row(now("TRUE", { done }))).toBe("done");
    expect(row(now("FALSE", { done, scans: 11 }))).toBe("done");
    expect(row(now("FALSE", { done, scans: 13 }))).toBe("gone");
    expect(row(now("FALSE", { done: { ...done, id: "b" }, scans: 13 }))).toBe("changes");
  });

  it("knows the same value in another spelling", () => {
    expect(equal("T#2s", "2s", "Time")).toBe(true);
    expect(equal("1.5", "1,5", "Real")).toBe(true);
    expect(equal("16#0010", "16", "Word")).toBe(true);
    expect(equal("'ab'", "ab", "String[10]")).toBe(true);
    expect(equal("'1'", "1.0", "String")).toBe(false);
    expect(equal("5", "6", "Int")).toBe(false);
  });
});

describe("a set in the project", () => {
  it("names what is about safety and how sure that is", () => {
    const all = [signal({ safety: "config" }), signal({ name: '"B"', address: "%I0.1", safety: "name" }), signal({ name: '"C"', address: "%I0.2" })];
    const of = (to: string, more = {}, plan: PlantPlan | null = null, confirmed = false) => safetyOf({ id: "a", values: [{ to, value: "1", ...more }] }, plan, all, () => confirmed)[0];
    expect(of('"a"')).toMatchObject({ guess: false });
    expect(of("%i0.0")).toMatchObject({ guess: false });
    expect(of('"B"')).toMatchObject({ guess: true });
    expect(of('"C"')).toBeUndefined();
    expect(of('"C"', { origin: "safety" })).toMatchObject({ guess: false });
    expect(of('"C"', {}, null, true)).toMatchObject({ guess: false });
    expect(of('"C"', {}, { name: "", spacing: 1, initial: [{ to: '"C"', value: "1", origin: "safety" }] })).toMatchObject({ guess: false });
  });

  it("leaves no trace when the last one goes", () => {
    const plan = withSet(null, "a", set);
    expect(plan.sets).toEqual([set]);
    expect(withSet(plan, "a", null)).toEqual({ name: "Instalacja", spacing: 1 });
    expect(asProposals(plan).sets![0]!.proposed).toBe(true);
    expect(set.proposed).toBeUndefined();
  });

  it("is refused when it is broken", () => {
    expect(parsePlan('{"sets":[{"id":"a","values":[{"to":"x"}]}]}')).toHaveProperty("error");
    expect(parsePlan('{"sets":[{"values":[]}]}')).toHaveProperty("error");
    expect(parsePlan(JSON.stringify({ sets: [set] }))).toHaveProperty("plan");
    expect(setWrong({ id: "a", values: [{ to: "X", value: "1" }, { to: "x ", value: "0" }] })).toContain("już w zestawie");
    expect(setWrong({ id: "a", values: Array.from({ length: 101 }, (_, i) => ({ to: `v${i}`, value: "1" })) })).toContain("100");
  });

  it("says why its button does nothing", () => {
    expect(closed(undefined, true, "run")).toContain("nie ma");
    expect(closed({ ...set, proposed: true }, true, "run")).toContain("propozycja");
    expect(closed(set, false, "run")).toContain("Symuluj");
    expect(closed(set, true, "stop")).toContain("nie pracuje");
    expect([closed(set, true, "run"), closed(set, true, "pause")]).toEqual(["", ""]);
  });
});

describe("the button", () => {
  const ok = <T>(data: T) => ({ ok: true, data });
  const applied = { refused: [], values: [['"D".x', "FALSE", "TRUE"]] };
  const plant = (more: object = {}) => scene.set({ plant: JSON.stringify({ name: "I", spacing: 1, sets: [{ ...set, ...more }] }), hmi: "" });
  beforeEach(async () => {
    vi.clearAllMocks();
    vi.stubGlobal("document", { visibilityState: "visible" });
    calls.apply.mockResolvedValue(ok(applied));
    calls.back.mockResolvedValue(ok(applied));
    calls.approved.mockResolvedValue(ok(null));
    calls.plant.mockResolvedValue(ok([]));
    const status = { state: "run", mirror: "", scans: 5, set: null } as unknown as S7Status;
    calls.status.mockResolvedValue(ok(status));
    plc.syncCurrentIntoCatalog();
    plc.activeProjectId = plc.projects[0]!.id!;
    s7.status = status;
    signs.all = [signal({ name: '"Z"' })];
    signs.set = "";
    sets.done = null;
    await plant();
  });

  it("writes the set that the user sees", async () => {
    await sets.apply("a");
    expect(calls.apply).toHaveBeenCalledWith(set);
    expect(plc.message).toContain("ustawiono 1");
    expect(sets.done?.after.get('"D".x')).toBe("TRUE");
  });

  it("opens the list instead of writing a proposal", async () => {
    await plant({ proposed: true });
    await sets.apply("a");
    expect(calls.apply).not.toHaveBeenCalled();
    expect(signs.set).toBe("a");
    await sets.approve("a");
    expect(calls.approved).toHaveBeenCalled();
    expect(sets.one("a")).toEqual(set);
  });

  it("asks about safety every time", async () => {
    await plant({ values: [{ to: '"D".x', value: "1", origin: "safety" }] });
    for (const yes of [false, true, true]) {
      const going = sets.apply("a");
      await vi.waitFor(() => expect(dialogs.current?.kind).toBe("confirm"));
      dialogs.reply(yes);
      await going;
    }
    expect(calls.apply).toHaveBeenCalledTimes(2);
  });

  it("asks as well when nobody knows the signals", async () => {
    signs.all = [];
    const going = sets.apply("a");
    await vi.waitFor(() => expect(dialogs.current?.kind).toBe("confirm"));
    dialogs.reply(false);
    await going;
    expect(calls.apply).not.toHaveBeenCalled();
  });

  it("names every variable that keeps it from writing", async () => {
    calls.apply.mockResolvedValue(ok({ refused: [{ to: "x", why: "missing" }, { to: "y", why: "forced" }], values: [] }));
    await sets.apply("a");
    expect(plc.message).toMatch(/^Nic nie zapisano.*x: nie ma.*y: jest wymuszona/);
    expect([signs.set, sets.done]).toEqual(["a", null]);
  });

  it("takes the last set back", async () => {
    await sets.back();
    expect(calls.back).not.toHaveBeenCalled();
    s7.status = { ...s7.status!, set: "a" };
    await sets.apply("a");
    s7.status = { ...s7.status!, set: "a" };
    await sets.back();
    expect(calls.back).toHaveBeenCalledTimes(1);
    expect(sets.done).toBeNull();
  });

  it("asks about safety on the way back even when the set has lost that signal", async () => {
    s7.status = { ...s7.status!, set: "a", written: [['"D".y', "safety"]] };
    const going = sets.back();
    await vi.waitFor(() => expect(dialogs.current?.kind).toBe("confirm"));
    dialogs.reply(false);
    await going;
    expect(calls.back).not.toHaveBeenCalled();
  });
});
