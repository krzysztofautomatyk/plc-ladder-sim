import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorBody, MirrorIndex, MirrorItem } from "../../../shared/types/mirror";

const calls = vi.hoisted(() => ({ edit: vi.fn(), all: vi.fn(), item: vi.fn(), change: vi.fn(), load: vi.fn() }));
vi.mock("../../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, tiaEdit: calls.edit, tiaEditAll: calls.all, tiaMirrorItem: calls.item, s7Change: calls.change, s7Load: calls.load, saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })) } };
});

import { plc } from "../../../shared/stores/plc.svelte";
import type { S7Reason, S7Status } from "../../../shared/types/s7";
import { s7 } from "../../sim7/s7.svelte";
import { itemMenu } from "../../mirror/treeMenu";
import { mirror } from "../../mirror/mirror.svelte";
import { Session } from "./session.svelte";
import { sessions } from "./sessions.svelte";

const net = (text: string) => ({ title: "", comment: "", language: "STL", text });
const bodyOf = (...texts: string[]): MirrorBody => ({ title: "", comment: "", facts: {}, sections: [], networks: texts.map(net) }) as unknown as MirrorBody;
const item = (id: number, name: string, more: Partial<MirrorItem> = {}): MirrorItem => ({ id, kind: "block", name, group: "", class: "FC", number: id, language: "STL", ...more });
const indexOf = (...items: MirrorItem[]) => ({ name: "P", path: "", readAt: "", subnets: [], devices: [], cpus: [{ name: "PLC", type: "", order: "", items, messages: null }] }) as unknown as MirrorIndex;
const texts = (s: Session) => s.body.networks.map((n) => n.text);

describe("the draft of a block", () => {
  it("goes back and forward one step at a time", () => {
    const s = new Session("block", "A", bodyOf("1", "2", "3"));
    const [first, , last] = s.nets;
    s.shift(last!, 0);
    s.drop(first!);
    expect(texts(s)).toEqual(["3", "2"]);
    s.undo();
    s.undo();
    expect([texts(s), s.dirty]).toEqual([["1", "2", "3"], false]);
    s.redo();
    expect(texts(s)).toEqual(["3", "1", "2"]);
    // A network keeps its number when it moves.
    expect(s.net(last!)!.text).toBe("3");
  });
  it("takes typing as one step", () => {
    const s = new Session("block", "A", bodyOf(""));
    for (const text of ["A", "A ", 'A "x"']) s.change(s.nets[0]!, { text }, "text");
    s.undo();
    expect([texts(s), s.canUndo]).toEqual([[""], false]);
  });
  it("puts a new network where it is asked for", () => {
    const s = new Session("block", "A", bodyOf("1", "2"));
    s.add([net("behind")], s.nets[0]!);
    s.add([net("first")], 0);
    s.add([net("end")]);
    expect(texts(s)).toEqual(["first", "1", "behind", "2", "end"]);
  });
  it("is not lost when the project brings a newer block", () => {
    const s = new Session("block", "A", bodyOf("1"));
    s.meet(bodyOf("newer"));
    expect(texts(s)).toEqual(["newer"]);
    s.change(s.nets[0]!, { text: "mine" });
    s.meet(bodyOf("newest"));
    expect(texts(s)).toEqual(["mine"]);
  });
});

describe("the drafts of a project", () => {
  const A = item(1, "A");
  const B = item(2, "B");
  let id = 0;
  beforeEach(async () => {
    sessions.discardAll();
    calls.item.mockReset().mockImplementation(async (_: string, at: number) => ({ ok: true, data: { ...(at === 1 ? A : B), body: bodyOf("1") } }));
    // Every change gives the project a new number, and the next one has to know it.
    calls.all.mockReset().mockImplementation(async (_: string, drafts: { id: number }[]) => ({ ok: true, data: { archived: { id: `p${++id}`, mirror: indexOf(A, B), changes: null }, items: drafts.map((d) => d.id), notes: [{ kind: "x", text: "y", item: 2, network: 1 }] } }));
    calls.edit.mockReset().mockImplementation(async (of: string, draft: { id: number }) => {
      if (of !== mirror.id) return { ok: false, error: "OLD" };
      await new Promise((r) => setTimeout(r, 1));
      return { ok: true, data: { archived: { id: `p${++id}`, mirror: indexOf(A, B), changes: null }, item: draft.id, notes: [] } };
    });
    await plc.newProject("S7", "siemens");
    mirror.take("p0", indexOf(A, B));
  });

  it("goes into the project one after the other", async () => {
    const [a, b] = [sessions.open(A, bodyOf("1")), sessions.open(B, bodyOf("1"))];
    a.change(a.nets[0]!, { text: "a" });
    b.change(b.nets[0]!, { text: "b" });
    expect(await Promise.all([sessions.apply(a), sessions.apply(b)])).toEqual([true, true]);
    expect(calls.edit.mock.calls.map(([, d]) => d.body.networks[0].text)).toEqual(["a", "b"]);
    expect(sessions.anyDirty).toBe(false);
  });
  it("stays when the block is refused", async () => {
    calls.edit.mockResolvedValue({ ok: false, error: "READ_ONLY: A" });
    const a = sessions.open(A, bodyOf("1"));
    a.change(a.nets[0]!, { text: "a" });
    expect(await sessions.applyAll()).toBe(false);
    expect([a.dirty, texts(a)]).toEqual([true, ["a"]]);
    expect(plc.message).toContain("Tego bloku nie można zmieniać");
  });
  it("goes into the project as one change when there are several", async () => {
    const [a, b] = [sessions.open(A, bodyOf("1")), sessions.open(B, bodyOf("1"))];
    a.change(a.nets[0]!, { text: "a" });
    b.change(b.nets[0]!, { text: "b" });
    expect(await sessions.applyAll()).toBe(true);
    expect(calls.edit).not.toHaveBeenCalled();
    expect(calls.all.mock.calls.map(([, drafts]) => drafts.map((d: { name: string }) => d.name))).toEqual([["A", "B"]]);
    expect([a.dirty, b.dirty, a.notes.length, b.notes.length]).toEqual([false, false, 0, 1]);
    expect(await sessions.applyAll()).toBe(true);
    expect(calls.all).toHaveBeenCalledTimes(1);
  });
  it("tells blocks of the same name in two CPUs apart", () => {
    const twin = item(7, "A");
    mirror.take("p0", { ...indexOf(A, B), cpus: [...indexOf(A, B).cpus, { ...indexOf(twin).cpus[0]!, name: "PLC_2" }] });
    const [first, second] = [sessions.open(A, bodyOf("1")), sessions.open(twin, bodyOf("2"))];
    expect(first).not.toBe(second);
    expect([sessions.itemOf(first)?.id, sessions.itemOf(second)?.id]).toEqual([1, 7]);
    mirror.openItem(twin);
    expect([mirror.cpu, mirror.byName.get("a")?.id]).toEqual([1, 7]);
    mirror.openItem(A);
    expect([mirror.cpu, mirror.byName.get("a")?.id]).toEqual([0, 1]);
  });
  it("does not mix blocks of the same name in two projects", async () => {
    const a = sessions.open(A, bodyOf("1"));
    a.change(a.nets[0]!, { text: "a" });
    await plc.newProject("Other", "siemens");
    mirror.take("p0", indexOf(A, B));
    expect(sessions.of(A)).toBeNull();
    expect([sessions.dirty.length, sessions.anyDirty]).toEqual([0, true]);
  });
  it("leaves alone what must not be changed", () => {
    expect([A, item(3, "S", { kind: "system" }), item(4, "P", { protected: true }), item(5, "I", { class: "InstanceDB" })].map((i) => sessions.can(i))).toEqual([true, false, false, false]);
  });

  describe("while the CPU runs", () => {
    const status = (mirror: string, state = "run") => ({ state, mirror, cpu: "PLC", cycleMs: 10, speed: 1, events: [], forces: [], blocks: 2 }) as unknown as S7Status;
    const answer = (id: string, refused: S7Reason[] = []) => ({ ok: true, data: { refused, fresh: ['"D".new'], changed: [], steps: [], events: [], plant: [], status: status(refused.length ? "p0" : id) } });
    const why: S7Reason = { kind: "index", text: "9", block: "A", item: 1, network: 1, stops: true };
    beforeEach(() => {
      vi.stubGlobal("document", { visibilityState: "hidden" });
      calls.load.mockReset().mockImplementation(async (id: string) => ({ ok: true, data: status(id, "stop") }));
      calls.change.mockReset().mockImplementation(async (id: string) => answer(id));
      s7.status = status("p0");
    });
    const written = () => {
      const a = sessions.open(A, bodyOf("1"));
      a.change(a.nets[0]!, { text: "a" });
      return a;
    };

    it("goes on with a good program without a stop", async () => {
      const a = written();
      expect(await sessions.apply(a)).toBe(true);
      expect(calls.change).toHaveBeenCalledWith(mirror.id, 0);
      expect(calls.load).not.toHaveBeenCalled();
      expect([a.dirty, s7.running]).toEqual([false, true]);
      expect(plc.message).toContain('"D".new');
    });
    it("keeps the program, the project and the draft when it refuses", async () => {
      calls.change.mockResolvedValue(answer("", [why]));
      const a = written();
      expect(await sessions.apply(a)).toBe(false);
      expect([a.dirty, a.refused, mirror.id, s7.running]).toEqual([true, [why], "p0", true]);
      expect(calls.load).not.toHaveBeenCalled();
      expect(plc.message).toContain("Indeks tablicy poza zakresem");
      // The way out: everything begins anew.
      expect(await sessions.apply(a, true)).toBe(true);
      expect(calls.load).toHaveBeenCalledWith(mirror.id, 0);
      expect([a.dirty, a.refused]).toEqual([false, []]);
    });
    it("keeps all of them when one is refused", async () => {
      calls.change.mockResolvedValue(answer("", [why]));
      const [a, b] = [written(), sessions.open(B, bodyOf("1"))];
      b.change(b.nets[0]!, { text: "b" });
      expect(await sessions.applyAll()).toBe(false);
      expect([a.dirty, b.dirty, a.together, b.refused, mirror.id]).toEqual([true, true, true, [why], "p0"]);
      expect(calls.load).not.toHaveBeenCalled();
    });
    it("loads from the start when nothing runs", async () => {
      s7.status = status("p0", "stop");
      expect(await sessions.apply(written())).toBe(true);
      expect(calls.change).not.toHaveBeenCalled();
      expect(calls.load).toHaveBeenCalled();
    });
  });

  it("has a menu for every block of the tree", () => {
    const labels = (i: MirrorItem) => itemMenu(i, () => {}).flatMap((s) => s.items).map((m) => m.label);
    expect(labels(A)).toEqual(expect.arrayContaining(["Otwórz", "Kopiuj nazwę", "Zastosuj", "Nowy blok…", "Dla AI…"]));
    expect(labels(item(3, "S", { kind: "system" }))).not.toContain("Zastosuj");
  });
});
