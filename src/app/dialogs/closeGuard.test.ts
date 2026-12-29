/**
 * Closing the window or reloading the page never loses unsaved edits silently.
 * Real `unsaved` registry and store; only the backend is a mock. The event, the
 * menu and the selection rectangles of a real window are not covered here.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {
    setUnsavedChanges: vi.fn(async () => ({ ok: true, data: null })),
    discardAndClose: vi.fn(async () => ({ ok: true, data: null })),
  },
  listenScanTick: vi.fn(async () => () => {}),
  listenMemory: vi.fn(async () => () => {}),
  listenFault: vi.fn(async () => () => {}),
}));

const PROGRAM = "Program (niewyeksportowany)";
const TAGS = "Tagi PLC (niezapisane)";
const NOT_REPORTED = "Unsaved changes not reported, the window may close without asking.";

const done = { ok: true as const, data: null };
const refused = (error: string) => ({ ok: false as const, error });

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}
const never = <T>() => new Promise<T>(() => {});

async function fresh() {
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { unsaved } = await import("../../shared/stores/unsaved.svelte");
  const { api } = await import("../../shared/ipc/api");
  const guard = await import("./closeGuard");
  const mocked = vi.mocked(api);

  /** An edit in the program and one in the tags. */
  const edit = () => {
    plc.addRung();
    unsaved.register("tags", { label: TAGS, isDirty: () => true });
  };
  const reports = () => mocked.setUnsavedChanges.mock.calls;
  /** Whether a page reload would be held back. */
  const holdsUnload = () => {
    const event = { preventDefault: vi.fn() };
    guard.onBeforeUnload(event as unknown as BeforeUnloadEvent);
    return event.preventDefault.mock.calls.length > 0;
  };
  return { plc, unsaved, api: mocked, guard, edit, reports, holdsUnload };
}

/** Lets every settled promise run, without moving the clock. */
const flush = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("reporting unsaved edits to the backend", () => {
  it("sends one report at a time and of the waiting ones only the newest", async () => {
    const { api, guard, reports } = await fresh();
    const first = deferred<typeof done>();
    api.setUnsavedChanges.mockReturnValueOnce(first.promise);

    void guard.reportUnsaved(true);
    void guard.reportUnsaved(false);
    void guard.reportUnsaved(true);
    void guard.reportUnsaved(false);
    await flush();
    expect(reports()).toEqual([[true]]);

    first.resolve(done);
    await flush();
    expect(reports()).toEqual([[true], [false]]);
  });

  it("shows a failed report in the message", async () => {
    const { plc, api, guard } = await fresh();
    api.setUnsavedChanges.mockResolvedValueOnce(refused("ipc down"));

    await guard.reportUnsaved(true);

    expect(plc.message).toBe(`${NOT_REPORTED} (ipc down)`);
  });

  it("holds the next report back for at most 1 s and says so", async () => {
    const { plc, api, guard, reports } = await fresh();
    api.setUnsavedChanges.mockReturnValueOnce(never());

    void guard.reportUnsaved(true);
    void guard.reportUnsaved(false);
    await vi.advanceTimersByTimeAsync(999);
    expect(reports()).toEqual([[true]]);
    expect(plc.message).toBe("");

    await vi.advanceTimersByTimeAsync(1);
    expect(reports()).toEqual([[true], [false]]);
    expect(plc.message).toContain(NOT_REPORTED);
  });

  it("reports the current state again after a late reply", async () => {
    const { api, guard, edit, reports } = await fresh();
    const late = deferred<typeof done>();
    api.setUnsavedChanges.mockReturnValueOnce(late.promise);

    void guard.reportUnsaved(false);
    edit();
    await vi.advanceTimersByTimeAsync(1000);
    expect(reports()).toEqual([[false]]);

    late.resolve(done);
    await flush();
    expect(reports()).toEqual([[false], [true]]);
  });
});

describe("a close request (E-06)", () => {
  it("reports, asks at once about every dirty source and stays after Keep editing", async () => {
    const { unsaved, api, guard, edit, reports } = await fresh();
    api.setUnsavedChanges.mockReturnValue(never());
    edit();

    const request = guard.onCloseRequested();
    expect(reports()).toEqual([[true]]);
    expect(unsaved.question).toEqual([PROGRAM, TAGS]);

    unsaved.answer(false);
    await request;
    expect(api.discardAndClose).not.toHaveBeenCalled();
    expect(unsaved.anyDirty).toBe(true);
  });

  it("closes once after Discard changes", async () => {
    const { unsaved, api, guard, edit } = await fresh();
    edit();

    const request = guard.onCloseRequested();
    expect(unsaved.question).toEqual([PROGRAM, TAGS]);
    unsaved.answer(true);
    await request;

    expect(api.discardAndClose).toHaveBeenCalledTimes(1);
  });

  it("closes at once, without a question, when nothing is unsaved", async () => {
    const { unsaved, api, guard, reports } = await fresh();

    const request = guard.onCloseRequested();
    expect(unsaved.question).toBeNull();
    await request;

    expect(reports()).toEqual([[false]]);
    expect(api.discardAndClose).toHaveBeenCalledTimes(1);
  });

  it("reports again for a second request and leaves the first question open", async () => {
    const { unsaved, api, guard, edit, reports } = await fresh();
    edit();
    let answered = false;
    const first = guard.onCloseRequested().then(() => (answered = true));
    await flush();

    await guard.onCloseRequested();
    await flush();

    expect(reports()).toEqual([[true], [true]]);
    expect(unsaved.question).toEqual([PROGRAM, TAGS]);
    expect(api.discardAndClose).not.toHaveBeenCalled();
    expect(answered).toBe(false);
    unsaved.answer(false);
    await first;
  });

  it("closes again without a question for a request after Discard changes", async () => {
    const { unsaved, api, guard, edit } = await fresh();
    edit();
    const first = guard.onCloseRequested();
    expect(unsaved.question).not.toBeNull();
    unsaved.answer(true);
    await first;

    const second = guard.onCloseRequested();
    expect(unsaved.question).toBeNull();
    await second;

    expect(api.discardAndClose).toHaveBeenCalledTimes(2);
  });
});

describe("File → Zakończ", () => {
  it("closes after the confirmation without another question, also when edits are unsaved", async () => {
    const { unsaved, api, guard, edit } = await fresh();
    edit();

    await guard.quitApplication();

    expect(unsaved.question).toBeNull();
    expect(api.discardAndClose).toHaveBeenCalledTimes(1);
  });

  it("returns to the normal guard when the window did not close", async () => {
    const { plc, unsaved, api, guard, edit, reports, holdsUnload } = await fresh();
    api.discardAndClose.mockResolvedValueOnce(refused("no window"));
    edit();

    await guard.quitApplication();
    await flush();

    expect(plc.message).toBe("Window not closed. Close it again. (no window)");
    expect(reports()).toEqual([[true]]);
    expect(holdsUnload()).toBe(true);
    void guard.onCloseRequested();
    expect(unsaved.question).toEqual([PROGRAM, TAGS]);
  });
});

describe("a page reload (D-13)", () => {
  it("is held back only while something is unsaved", async () => {
    const { edit, holdsUnload } = await fresh();
    expect(holdsUnload()).toBe(false);

    edit();
    expect(holdsUnload()).toBe(true);
  });

  it("is not held back after Discard changes", async () => {
    const { unsaved, guard, edit, holdsUnload } = await fresh();
    edit();
    expect(holdsUnload()).toBe(true);

    const request = guard.onCloseRequested();
    unsaved.answer(true);
    await request;

    expect(holdsUnload()).toBe(false);
  });

  it("is held back again, with the reason shown, when the window did not close", async () => {
    const { plc, unsaved, api, guard, edit, reports, holdsUnload } = await fresh();
    api.discardAndClose.mockResolvedValueOnce(refused("no window"));
    edit();

    const request = guard.onCloseRequested();
    unsaved.answer(true);
    await request;
    await flush();

    expect(plc.message).toBe("Window not closed. Close it again. (no window)");
    expect(reports()).toEqual([[true], [true]]);
    expect(holdsUnload()).toBe(true);
    void guard.onCloseRequested();
    expect(unsaved.question).toEqual([PROGRAM, TAGS]);
  });
});

describe("the context menu (D-15)", () => {
  const element = (tagName: string, more: Record<string, unknown> = {}) =>
    ({ tagName, isContentEditable: false, ...more }) as unknown as EventTarget;
  const input = (type: string) => element("INPUT", { type });

  const kept: [string, EventTarget | null, boolean][] = [
    ["a text field", input("text"), false],
    ["a number field", input("number"), false],
    ["a textarea", element("TEXTAREA"), false],
    ["editable content", element("DIV", { isContentEditable: true }), false],
    ["a click on the selection", element("SPAN"), true],
  ];
  const removed: [string, EventTarget | null][] = [
    ["a checkbox", input("checkbox")],
    ["a select", element("SELECT", { type: "select-one" })],
    ["a button", element("BUTTON", { type: "button" })],
    ["an SVG element", element("rect")],
    ["no target", null],
  ];

  it.each(kept)("stays on %s", async (_name, target, onSelection) => {
    const { guard } = await fresh();
    expect(guard.keepsContextMenu(target, onSelection)).toBe(true);
  });

  it.each(removed)("is removed on %s, with or without unsaved edits", async (_name, target) => {
    const { guard, edit } = await fresh();
    expect(guard.keepsContextMenu(target, false)).toBe(false);

    edit();
    expect(guard.keepsContextMenu(target, false)).toBe(false);
  });

  const selection = (isCollapsed: boolean) => {
    const range = { getClientRects: () => [{ left: 10, right: 60, top: 10, bottom: 24 }] };
    return { isCollapsed, rangeCount: 1, getRangeAt: () => range } as unknown as Selection;
  };

  it("counts a click as on the selection only inside its rectangles", async () => {
    const { guard } = await fresh();

    expect(guard.isOnSelection(selection(false), 30, 16)).toBe(true);
    expect(guard.isOnSelection(selection(false), 200, 16)).toBe(false);
    expect(guard.isOnSelection(selection(false), 30, 100)).toBe(false);
    expect(guard.isOnSelection(selection(true), 30, 16)).toBe(false);
    expect(guard.isOnSelection(null, 30, 16)).toBe(false);
  });

  it("is removed beside a selection that exists elsewhere, and stays on it", async () => {
    const { guard } = await fresh();
    vi.stubGlobal("window", { getSelection: () => selection(false) });
    const prevented = (clientX: number) => {
      const event = { target: element("SPAN"), clientX, clientY: 16, preventDefault: vi.fn() };
      guard.onContextMenu(event as unknown as MouseEvent);
      return event.preventDefault.mock.calls.length > 0;
    };

    expect(prevented(30)).toBe(false);
    expect(prevented(200)).toBe(true);
  });
});
