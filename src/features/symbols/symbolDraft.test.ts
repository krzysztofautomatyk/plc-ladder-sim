/**
 * Unsaved PLC tags survive a visit to another view, and the one question of the
 * app covers them. Effects do not run in this test environment, so `open` calls
 * `sync` the way the effect in the view does.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PlcSymbol } from "../../shared/types";

const backend = vi.hoisted(() => ({ symbols: [] as unknown[] }));

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => {
  // Tauri always delivers a new object.
  const ok = <T>(data: T) => ({ ok: true, data: structuredClone(data) });
  return {
    api: {
      getSymbols: vi.fn(async () => ok({ symbols: backend.symbols })),
      setSymbols: vi.fn(async (symbols: PlcSymbol[]) => {
        backend.symbols = structuredClone(symbols);
        return ok({ symbols: backend.symbols });
      }),
      updateProgram: vi.fn(async () =>
        ok({ name: "p", version: "1", hash: "hash", instruction_count: 1 })
      ),
      setHolding: vi.fn(async () => ok(0)),
      setDiscrete: vi.fn(async () => ok(true)),
      getModbusStatus: vi.fn(async () =>
        ok({
          enabled: false,
          running: false,
          port: 5020,
          bind: "127.0.0.1",
          write_enabled: false,
          last_error: "",
        })
      ),
      setModbusMap: vi.fn(async (map: unknown) => ok(map)),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

const tag: PlcSymbol = {
  id: "s_i0",
  name: "Start_PB",
  area: "discrete",
  index: 0,
  data_type: "bool",
  comment: "Start pushbutton",
  address_display: "I0",
};

const TAGS = "Tagi PLC (niezapisane)";

const snapshot = (value: unknown) => JSON.parse(JSON.stringify(value));

async function freshStore() {
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { unsaved } = await import("../../shared/stores/unsaved.svelte");
  const { api } = await import("../../shared/ipc/api");
  const { symbolDraft: draft } = await import("./symbolDraft.svelte");
  /** What the view does when it is mounted. */
  const open = () => draft.sync(plc.symbols);
  await plc.refreshSymbols();
  return { plc, unsaved, api: vi.mocked(api), draft, open };
}

/** The view as it would be rendered now. */
async function viewHtml() {
  // Imported after `resetModules`, so that renderer and view share one runtime.
  const { render } = await import("svelte/server");
  const { default: View } = await import("./SymbolTableView.svelte");
  return render(View).body.replace(/<!--.*?-->/g, "");
}

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
  backend.symbols = [{ ...tag }];
});

describe("the tag draft", () => {
  it("is clean before the view was ever opened, and shows the backend tags after", async () => {
    const { plc, unsaved, draft, open } = await freshStore();

    expect(plc.symbols).toEqual([tag]);
    expect(draft.rows).toEqual([]);
    expect(unsaved.anyDirty).toBe(false);

    open();

    expect(snapshot(draft.rows)).toEqual([tag]);
    expect(unsaved.anyDirty).toBe(false);
  });

  it("keeps an edit for the next visit and says that it is not saved", async () => {
    const { plc, unsaved, draft, open } = await freshStore();
    open();
    draft.rows[0].name = "Renamed";

    plc.setView("ladder");
    await plc.refreshSymbols();
    plc.setView("tags");
    open();

    expect(draft.rows[0].name).toBe("Renamed");
    expect(unsaved.anyDirty).toBe(true);
    const html = await viewHtml();
    expect(html).toContain('value="Renamed"');
    expect(html).toContain('role="status"');
    expect(html).toContain(
      "Unsaved changes: the ladder keeps using the saved tags until you press Save table."
    );
  });

  it("shows no bar without an edit", async () => {
    const { open } = await freshStore();
    open();

    const html = await viewHtml();

    expect(html).toContain('value="Start_PB"');
    expect(html).not.toContain('role="status"');
  });

  it("takes other content from the backend and is clean", async () => {
    const { plc, unsaved, draft, open } = await freshStore();
    open();
    draft.rows[0].name = "Renamed";
    backend.symbols = [{ ...tag, name: "Other" }];

    await plc.refreshSymbols();
    open();

    expect(draft.rows[0].name).toBe("Other");
    expect(unsaved.anyDirty).toBe(false);
  });

  it.each([
    { edit: "a tag changed", change: (rows: PlcSymbol[]) => void (rows[0].comment = "x") },
    { edit: "a tag added", change: (rows: PlcSymbol[]) => void rows.push({ ...tag, id: "new" }) },
    { edit: "a tag removed", change: (rows: PlcSymbol[]) => void rows.pop() },
  ])("is unsaved with $edit", async ({ change }) => {
    const { unsaved, draft, open } = await freshStore();
    open();

    change(draft.rows);

    expect(unsaved.anyDirty).toBe(true);
  });

  it("is clean when Save table would send the saved tags", async () => {
    const { unsaved, draft, open } = await freshStore();
    open();

    draft.rows[0].name = "Start_PB  ";

    expect(unsaved.anyDirty).toBe(false);
  });
});

describe("Save table", () => {
  it("sends the cleaned rows and leaves a clean draft", async () => {
    const { unsaved, api, draft, open } = await freshStore();
    open();
    draft.rows[0].name = "  Go  ";
    draft.rows.push({ ...tag, id: "new", name: "   ", area: "coil", index: 3 });

    expect(await draft.save()).toBeNull();

    const sent = [
      { ...tag, name: "Go" },
      { ...tag, id: "new", name: "Unnamed", area: "coil", index: 3, address_display: "Q3" },
    ];
    expect(api.setSymbols).toHaveBeenCalledExactlyOnceWith(sent);
    expect(snapshot(draft.rows)).toEqual(sent);
    expect(unsaved.anyDirty).toBe(false);
  });

  it("keeps the edit and returns the error when the backend refuses", async () => {
    const { plc, unsaved, api, draft, open } = await freshStore();
    open();
    draft.rows[0].name = "Renamed";
    api.setSymbols.mockResolvedValueOnce({ ok: false, error: "tags refused" });

    expect(await draft.save()).toBe("tags refused");

    expect(plc.message).toBe("tags refused");
    expect(draft.rows[0].name).toBe("Renamed");
    expect(unsaved.anyDirty).toBe(true);
  });
});

describe("Water Tank with an edited tag table", () => {
  /** The backend already holds the tags that Water Tank writes. */
  async function edited() {
    const { createWaterTankSymbols } = await import("../../shared/samples/waterTankProgram");
    backend.symbols = createWaterTankSymbols();
    const store = await freshStore();
    store.open();
    store.draft.rows[0].name = "Renamed";
    return store;
  }

  it("shows the backend tags after Discard changes", async () => {
    const { plc, unsaved, draft } = await edited();

    const done = plc.loadWaterTank();
    expect(unsaved.question).toEqual([TAGS]);
    unsaved.answer(true);
    await done;

    expect(snapshot(draft.rows)).toEqual(snapshot(plc.symbols));
    expect(unsaved.anyDirty).toBe(false);
  });

  it("keeps the edit after Keep editing", async () => {
    const { plc, unsaved, draft } = await edited();

    const done = plc.loadWaterTank();
    expect(unsaved.question).toEqual([TAGS]);
    unsaved.answer(false);
    await done;

    expect(draft.rows[0].name).toBe("Renamed");
    expect(unsaved.anyDirty).toBe(true);
  });
});

describe("tags added from the diagram", () => {
  const pump: PlcSymbol = { ...tag, id: "s_i5", name: "Pompa", index: 5, address_display: "I5" };

  it("are saved at once and leave the unsaved rows of the table unsaved", async () => {
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { symbolDraft } = await import("./symbolDraft.svelte");
    await plc.saveSymbols([tag]);
    symbolDraft.sync(plc.symbols);
    symbolDraft.rows[0]!.comment = "changed";
    expect(await symbolDraft.addTags([pump])).toBeNull();
    symbolDraft.sync(plc.symbols);
    expect(plc.symbols.map((s) => [s.name, s.comment])).toEqual([["Start_PB", tag.comment], ["Pompa", pump.comment]]);
    expect(symbolDraft.rows.map((s) => [s.name, s.comment])).toEqual([["Start_PB", "changed"], ["Pompa", pump.comment]]);
    expect(symbolDraft.isDirty()).toBe(true);
  });

  it("disappear from the rows when the backend refuses them", async () => {
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { symbolDraft } = await import("./symbolDraft.svelte");
    const { api } = await import("../../shared/ipc/api");
    await plc.saveSymbols([tag]);
    symbolDraft.sync(plc.symbols);
    symbolDraft.rows[0]!.comment = "changed";
    vi.mocked(api.setSymbols).mockResolvedValueOnce({ ok: false, data: null, error: "no" } as never);
    expect(await symbolDraft.addTags([pump])).toBe("no");
    symbolDraft.sync(plc.symbols);
    expect(symbolDraft.rows.map((s) => [s.name, s.comment])).toEqual([["Start_PB", "changed"]]);
  });
});
