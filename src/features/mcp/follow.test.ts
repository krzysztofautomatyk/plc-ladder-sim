/** What a client does to the project and the simulation has to show in the window. */
import { beforeEach, describe, expect, it, vi } from "vitest";
const calls = vi.hoisted(() => ({ index: vi.fn(), item: vi.fn(), status: vi.fn() }));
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
    },
  };
});
import { mirror } from "../mirror/mirror.svelte";
import type { MirrorIndex } from "../../shared/types/mirror";
import { s7 } from "../sim7/s7.svelte";
import { followClient } from "./follow";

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
    calls.item.mockResolvedValue({ ok: false, error: "" });
    calls.status.mockResolvedValue({ ok: true, data: { state: "empty", mirror: "" } });
  });

  it("takes up the import that has replaced the open one, once", async () => {
    await Promise.all([followClient(changed), followClient(changed)]);
    await followClient(changed);
    expect(mirror.id).toBe("two");
    expect(calls.index).toHaveBeenCalledTimes(1);
  });

  it("reads the open block again", async () => {
    mirror.openItem(mirror.items.get(1)!);
    await followClient(changed);
    expect(calls.item).toHaveBeenCalledWith("two", 1);
  });

  it("leaves another project alone, also one opened in the meantime", async () => {
    await followClient({ import: { from: ["zero"], to: "two" }, simulated: "" });
    expect([mirror.id, calls.index.mock.calls.length]).toEqual(["one", 0]);
    calls.index.mockImplementation(async () => {
      mirror.replace("other", index);
      return { ok: true, data: index };
    });
    await followClient(changed);
    expect(mirror.id).toBe("other");
  });

  it("shows a simulator that the client has loaded", async () => {
    await followClient({ import: null, simulated: "zero" });
    expect(calls.status).not.toHaveBeenCalled();
    calls.status.mockResolvedValue({ ok: true, data: { state: "stop", mirror: "one", cycleMs: 10, speed: 1 } });
    await followClient({ import: null, simulated: "one" });
    expect(s7.on).toBe(true);
    await followClient({ import: null, simulated: "one" });
    expect(calls.status.mock.calls.length).toBeLessThanOrEqual(2);
    s7.status = null;
  });
});
