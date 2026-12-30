/** What a client does to the project and the simulation has to show in the window. */
import { beforeEach, describe, expect, it, vi } from "vitest";
const calls = vi.hoisted(() => ({ index: vi.fn(), item: vi.fn(), status: vi.fn(), decide: vi.fn(), load: vi.fn() }));
vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  const none = async () => ({ ok: true, data: [] });
  return {
    ...real,
    api: {
      ...real.api,
      tiaMirrorIndex: calls.index,
      tiaMirrorItem: calls.item,
      tiaMirrorTags: none,
      tiaMirrorCalls: none,
      s7Status: calls.status,
      s7Notes: none,
      tiaDecideImport: calls.decide,
      s7Load: calls.load,
    },
  };
});
import { mirror } from "../mirror/mirror.svelte";
import type { MirrorIndex } from "../../shared/types/mirror";
import { s7 } from "../sim7/s7.svelte";
import { clientImport } from "./follow.svelte";

const index = {
  format: 1, project: "P", version: "V19", devices: [],
  cpus: [{ name: "PLC", items: [{ id: 1, kind: "block", class: "DB", number: 1, name: "A", group: "", language: "DB" }] }],
} as unknown as MirrorIndex;
const changed = { import: { from: ["zero", "one"], to: "two" }, simulated: "" };

describe("following an AI client", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubGlobal("document", { visibilityState: "visible" });
    s7.status = null;
    mirror.replace("one", index);
    calls.index.mockResolvedValue({ ok: true, data: index });
    calls.decide.mockResolvedValue({ ok: true, data: true });
    calls.load.mockResolvedValue({ ok: false, error: "" });
    calls.item.mockResolvedValue({ ok: false, error: "" });
    calls.status.mockResolvedValue({ ok: true, data: { state: "empty", mirror: "" } });
  });

  it("takes up the import that has replaced the open one only when the user agrees, once", async () => {
    await clientImport.follow(changed);
    expect([mirror.id, clientImport.offered]).toEqual(["one", "two"]);
    expect(calls.index).not.toHaveBeenCalled();
    await Promise.all([clientImport.decide(true), clientImport.decide(true)]);
    expect([mirror.id, clientImport.offered]).toEqual(["two", null]);
    expect(calls.decide.mock.calls).toEqual([["two", true]]);
    // The status from before the decision says nothing about the new one.
    await clientImport.follow(changed);
    expect(clientImport.offered).toBeNull();
  });

  it("reads the open block again", async () => {
    mirror.openItem(mirror.items.get(1)!);
    await clientImport.follow(changed);
    await clientImport.decide(true);
    expect(calls.item).toHaveBeenCalledWith("two", 1);
  });

  it("keeps the project of the user and takes the values out of the simulator", async () => {
    calls.status.mockResolvedValue({ ok: true, data: { state: "stop", mirror: "two", cycleMs: 10, speed: 1 } });
    await clientImport.follow(changed);
    await clientImport.decide(false);
    expect([mirror.id, clientImport.offered]).toEqual(["one", null]);
    expect(calls.decide).toHaveBeenCalledWith("two", false);
    expect(calls.load).toHaveBeenCalledWith("one", 0);
  });

  it("leaves another project alone, also one opened in the meantime", async () => {
    await clientImport.follow({ import: { from: ["zero"], to: "two" }, simulated: "" });
    expect(clientImport.offered).toBeNull();
    await clientImport.follow(changed);
    calls.index.mockImplementation(async () => {
      mirror.replace("other", index);
      return { ok: true, data: index };
    });
    await clientImport.decide(true);
    expect(mirror.id).toBe("other");
  });

  it("shows a simulator that the client has loaded", async () => {
    await clientImport.follow({ import: null, simulated: "zero" });
    expect(calls.status).not.toHaveBeenCalled();
    calls.status.mockResolvedValue({ ok: true, data: { state: "stop", mirror: "one", cycleMs: 10, speed: 1 } });
    await clientImport.follow({ import: null, simulated: "one" });
    expect(s7.on).toBe(true);
    await clientImport.follow({ import: null, simulated: "one" });
    expect(calls.status.mock.calls.length).toBeLessThanOrEqual(2);
    s7.status = null;
  });
});
