/**
 * The registry of unsaved sources: what an action is asked about, and how the
 * one open question is answered.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

beforeEach(() => {
  vi.resetModules();
});

/** A fresh registry with a program and a tags source, both clean. */
async function freshRegistry() {
  const { unsaved } = await import("./unsaved.svelte");
  const state = { program: false, tags: false };
  const reloadTags = vi.fn();
  unsaved.register("program", { label: "Program", isDirty: () => state.program });
  unsaved.register("tags", { label: "Tags", isDirty: () => state.tags, reload: reloadTags });
  return { unsaved, state, reloadTags };
}

describe("asking before a loss", () => {
  it("does not ask when everything is clean or the id is not registered", async () => {
    const { unsaved, state } = await freshRegistry();

    await expect(unsaved.confirmDiscard()).resolves.toBe(true);
    await expect(unsaved.confirmDiscard(["modbusMap"])).resolves.toBe(true);
    state.tags = true;
    await expect(unsaved.confirmDiscard(["program", "allocation"])).resolves.toBe(true);
    expect(unsaved.question).toBeNull();
  });

  it("names only the dirty sources that the action asks about", async () => {
    const { unsaved, state } = await freshRegistry();
    state.program = true;
    state.tags = true;

    void unsaved.confirmDiscard(["tags", "modbusMap"]);
    expect(unsaved.question).toEqual(["Tags"]);
    unsaved.answer(false);

    void unsaved.confirmDiscard();
    expect(unsaved.question).toEqual(["Program", "Tags"]);
  });

  it.each([true, false])("resolves with the answer %s and can ask again", async (discard) => {
    const { unsaved, state } = await freshRegistry();
    state.program = true;

    const first = unsaved.confirmDiscard();
    unsaved.answer(discard);

    await expect(first).resolves.toBe(discard);
    expect(unsaved.question).toBeNull();
    void unsaved.confirmDiscard();
    expect(unsaved.question).toEqual(["Program"]);
  });

  it("refuses a second question and keeps the first one waiting", async () => {
    const { unsaved, state } = await freshRegistry();
    state.program = true;
    let answered: boolean | undefined;

    const first = unsaved.confirmDiscard().then((discard) => (answered = discard));
    await expect(unsaved.confirmDiscard()).resolves.toBe(false);

    expect(answered).toBeUndefined();
    expect(unsaved.question).toEqual(["Program"]);
    unsaved.answer(true);
    await first;
    expect(answered).toBe(true);
  });

  it("ignores an answer without a question", async () => {
    const { unsaved, state } = await freshRegistry();

    unsaved.answer(true);

    expect(unsaved.question).toBeNull();
    state.program = true;
    void unsaved.confirmDiscard();
    expect(unsaved.question).toEqual(["Program"]);
  });
});

describe("sources", () => {
  it("is dirty when any source is", async () => {
    const { unsaved, state } = await freshRegistry();
    expect(unsaved.anyDirty).toBe(false);

    state.tags = true;

    expect(unsaved.anyDirty).toBe(true);
  });

  it("reloads a source that can reload and ignores the others", async () => {
    const { unsaved, reloadTags } = await freshRegistry();

    unsaved.reload("program");
    unsaved.reload("modbusMap");
    expect(reloadTags).not.toHaveBeenCalled();

    unsaved.reload("tags");
    expect(reloadTags).toHaveBeenCalledOnce();
  });
});
