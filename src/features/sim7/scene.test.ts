/** The scene of a project: saved in it, with a history of its own, and changed by an AI client. */
import { beforeEach, describe, expect, it, vi } from "vitest";
const calls = vi.hoisted(() => ({ offered: vi.fn(), close: vi.fn(), save: vi.fn() }));
vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, s7SceneOffered: calls.offered, s7SceneClose: calls.close, saveWorkspace: calls.save } };
});
import { plc } from "../../shared/stores/plc.svelte";
import { scene } from "./scene.svelte";

const offer = (more: object = {}) => ({ ok: true, data: { to: "r2", client: "ai", conflict: false, texts: { plant: '{"name":"AI"}', hmi: "" }, ...more } });

describe("scene of a project", () => {
  beforeEach(async () => {
    vi.clearAllMocks();
    calls.save.mockResolvedValue({ ok: true });
    calls.close.mockResolvedValue({ ok: true, data: true });
    plc.syncCurrentIntoCatalog();
    plc.activeProjectId = plc.projects[0]!.id!;
    scene.offered = null;
    await scene.set({ plant: "", hmi: "" });
  });

  it("goes back and forth without the program", async () => {
    await scene.set({ plant: "A", hmi: "1" });
    await scene.set({ plant: "A", hmi: "2" }, "same");
    await scene.set({ plant: "A", hmi: "3" }, "same");
    expect(plc.mainProgram.program.metadata).toMatchObject({ "s7:plant": "A", "s7:hmi": "3" });
    await scene.undo();
    expect(scene.texts.hmi).toBe("1");
    await scene.redo();
    expect(scene.texts.hmi).toBe("3");
  });

  it("stays when a change of the program is undone", async () => {
    const before = plc.editorSnapshot();
    await scene.set({ plant: "A", hmi: "B" });
    expect(plc.editorSnapshot()).toBe(before);
    expect(plc.restoreEditorSnapshot(before)).toBe(true);
    expect(scene.texts).toEqual({ plant: "A", hmi: "B" });
  });

  it("is saved with the project", async () => {
    await scene.set({ plant: "A", hmi: "B" });
    const main = plc.buildProjectFile().programs!.find((p) => p.kind === "main")!;
    expect(main.program.metadata).toMatchObject({ "s7:plant": "A", "s7:hmi": "B" });
  });

  it("takes up what a client has saved only when the user agrees, as one step", async () => {
    calls.offered.mockResolvedValue(offer());
    const id = plc.activeProjectId!;
    await scene.follow([[id, "r2"]]);
    expect([scene.texts.plant, scene.offered?.to]).toEqual(["", "r2"]);
    expect(calls.close).not.toHaveBeenCalled();
    await scene.decide(true);
    expect(scene.texts.plant).toContain("AI");
    expect(calls.close).toHaveBeenCalledWith(id, "r2", true);
    await scene.undo();
    expect(scene.texts.plant).toBe("");
  });

  it("asks the user when both have changed something", async () => {
    await scene.set({ plant: "mine", hmi: "" });
    calls.offered.mockResolvedValue(offer({ conflict: true }));
    const id = plc.activeProjectId!;
    await scene.follow([[id, "r2"]]);
    expect([scene.texts.plant, scene.offered?.to]).toEqual(["mine", "r2"]);
    await scene.decide(false);
    expect(calls.close).toHaveBeenCalledWith(id, "r2", false);
    expect([scene.texts.plant, scene.offered]).toEqual(["mine", null]);
  });

  it("does not write over what the user has changed while it asked", async () => {
    calls.offered.mockImplementation(async () => {
      await scene.set({ plant: "mine", hmi: "" });
      return offer();
    });
    await scene.follow([[plc.activeProjectId!, "r2"]]);
    expect(scene.texts.plant).toBe("mine");
    expect(calls.close).not.toHaveBeenCalled();
  });

  it("leaves a project alone that is not open", async () => {
    const other = { ...plc.buildProjectFile(), id: "other" };
    plc.projects = [...plc.projects, other];
    calls.offered.mockResolvedValue(offer());
    await scene.follow([["other", "r2"], ["gone", "r9"]]);
    expect([calls.offered.mock.calls.length, scene.offered]).toEqual([0, null]);
    expect(plc.projects.find((p) => p.id === "other")).toEqual(other);
  });
});
