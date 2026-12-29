import { beforeEach, describe, expect, it, vi } from "vitest";
const calls = vi.hoisted(() => ({ edit: vi.fn(), item: vi.fn(), revert: vi.fn() }));
vi.mock("../../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, tiaEdit: calls.edit, tiaRevert: calls.revert, tiaMirrorItem: calls.item } };
});
import { plc } from "../../../shared/stores/plc.svelte";
import { editor } from "./editor.svelte";
import { mirror } from "../mirror.svelte";
import type { MirrorIndex } from "../../../shared/types/mirror";

const index = (first: string, second: string) =>
  ({
    format: 1, project: "P", version: "V19", devices: [],
    cpus: [{ name: "PLC", items: [first, second].map((name, i) => ({ id: i + 1, kind: "block", class: "FC", number: i + 1, name, group: "", language: "SCL" })) }],
  }) as unknown as MirrorIndex;

describe("the block that is being changed", () => {
  beforeEach(() => {
    editor.close();
    vi.clearAllMocks();
    mirror.replace("one", index("A", "B"));
  });
  const change = (title: string, kind = "") => editor.set({ ...editor.body!, title }, kind);

  it("goes back and forth, typing in one step", () => {
    editor.open(mirror.items.get(1)!, undefined);
    change("a", "t");
    change("ab", "t");
    change("x");
    editor.undo();
    expect(editor.body!.title).toBe("ab");
    editor.undo();
    expect([editor.body!.title, editor.dirty]).toEqual(["", false]);
    editor.redo();
    expect(editor.body!.title).toBe("ab");
  });

  it("is not lost to another block", () => {
    editor.open(mirror.items.get(1)!, undefined);
    change("mine");
    editor.open(mirror.items.get(2)!, undefined);
    expect([editor.item, editor.body!.title]).toEqual([1, "mine"]);
    expect(plc.message).toContain("bloku A");
  });

  it("is saved to its name when a new import has other numbers", async () => {
    editor.open(mirror.items.get(1)!, undefined);
    change("mine");
    mirror.replace("two", index("B", "A"));
    calls.edit.mockResolvedValue({ ok: true, data: { archived: { id: "three", mirror: index("B", "A") }, item: 2, notes: [] } });
    calls.item.mockResolvedValue({ ok: false, error: "" });
    expect(await editor.apply()).toBe(true);
    expect(calls.edit.mock.calls[0]).toMatchObject(["two", { id: 2, name: "A", body: { title: "mine" } }]);
    expect([mirror.id, editor.dirty]).toEqual(["three", false]);
  });

  it("keeps the draft when it cannot be saved", async () => {
    editor.open(mirror.items.get(1)!, undefined);
    change("mine");
    calls.edit.mockResolvedValue({ ok: false, error: "READ_ONLY: A" });
    expect(await editor.apply()).toBe(false);
    expect([editor.dirty, plc.message]).toEqual([true, "Tego bloku nie można zmieniać: A"]);
  });
});
