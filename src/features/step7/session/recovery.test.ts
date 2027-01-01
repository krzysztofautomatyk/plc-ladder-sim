import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorBody, MirrorIndex, MirrorItem } from "../../../shared/types/mirror";

const calls = vi.hoisted(() => ({ save: vi.fn(), load: vi.fn(), item: vi.fn() }));
vi.mock("../../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, saveBlockDrafts: calls.save, loadBlockDrafts: calls.load, tiaMirrorItem: calls.item, saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })) } };
});

import { plc } from "../../../shared/stores/plc.svelte";
import { mirror } from "../../mirror/mirror.svelte";
import { readDrafts, recovery, sumOf } from "./recovery.svelte";
import { sessions } from "./sessions.svelte";

const body = (text: string): MirrorBody => ({ title: "", comment: "", facts: {}, sections: [], networks: [{ title: "", comment: "", language: "STL", text }] });
const A: MirrorItem = { id: 1, kind: "block", name: "A", group: "", class: "FC", number: 1, language: "STL" };
const index = { name: "P", path: "", readAt: "", subnets: [], devices: [], cpus: [{ name: "PLC", type: "", order: "", items: [A], messages: null }] } as unknown as MirrorIndex;
const file = (...drafts: object[]) => JSON.stringify({ schema: "plc-ladder-sim-drafts", version: 1, drafts });
const written = () => readDrafts(calls.save.mock.calls.at(-1)![0]);

describe("the recovery copy of blocks", () => {
  beforeEach(async () => {
    sessions.discardAll();
    calls.save.mockReset().mockResolvedValue({ ok: true, data: null });
    calls.load.mockReset().mockResolvedValue({ ok: true, data: null });
    calls.item.mockReset().mockResolvedValue({ ok: true, data: { ...A, body: body("old") } });
    await plc.newProject("S7", "siemens");
    mirror.take("p0", index);
  });

  it("is no copy when the file is strange", () => {
    expect([null, "", "{", "[]", file(), file({ name: "x" }), '{"schema":"other","drafts":[]}'].map(readDrafts)).toEqual([[], [], [], [], [], [], []]);
  });

  it("is written when something was changed, once, and emptied when it is applied", async () => {
    await recovery.start();
    const a = sessions.open(A, body("old"));
    a.set(body("new"));
    await recovery.keep(true);
    await recovery.keep(true);
    expect(calls.save).toHaveBeenCalledTimes(1);
    expect(written().map((d) => [d.name, d.body.networks[0]!.text])).toEqual([["A", "new"]]);
    a.kept(a.body, []);
    await recovery.keep(true);
    expect(written()).toEqual([]);
  });

  it("is offered with its project and comes back as a draft, never into the project", async () => {
    const project = plc.activeProjectId!;
    const kept = { project, projectName: "S7", kind: "block", name: "A", base: sumOf(JSON.stringify(body("old"))), at: "x", body: body("lost") };
    calls.load.mockResolvedValue({ ok: true, data: file(kept, { ...kept, project: "other" }) });
    await recovery.start();
    await recovery.offer(project);
    expect(recovery.offered.map((d) => d.project)).toEqual([project]);
    recovery.restore();
    const back = sessions.of(A)!;
    expect([back.dirty, back.body.networks[0]!.text]).toEqual([true, "lost"]);
    back.undo();
    expect([back.dirty, back.body.networks[0]!.text]).toEqual([false, "old"]);
    // The one of the other project waits for it.
    await recovery.keep(true);
    expect(written().map((d) => d.project)).toEqual(["other"]);
  });
});
