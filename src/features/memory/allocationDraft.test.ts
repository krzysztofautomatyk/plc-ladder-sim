/**
 * Unsaved memory allocation survives a visit to another view and a refused
 * save. Effects do not run in this test environment, so `open` calls `sync` the
 * way the effect in the view does.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MemoryConfig } from "../../shared/types";

const backend = vi.hoisted(() => ({ config: {} as unknown }));

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => {
  // Tauri always delivers a new object.
  const ok = <T>(data: T) => ({ ok: true, data: structuredClone(data) });
  const info = () =>
    ok({
      config: backend.config,
      limits: {
        inputs: 4096,
        outputs: 4096,
        markers: 4096,
        data16: 4096,
        data32: 2048,
        internal16: 4096,
        timers: 256,
        counters: 256,
      },
      register_pool: 4096,
    });
  return {
    api: {
      getMemoryConfig: vi.fn(async () => info()),
      setMemoryConfig: vi.fn(async (config: MemoryConfig) => {
        backend.config = structuredClone(config);
        return info();
      }),
      updateProgram: vi.fn(async () =>
        ok({ name: "p", version: "1", hash: "hash", instruction_count: 1 })
      ),
      setHolding: vi.fn(async () => ok(0)),
      setDiscrete: vi.fn(async () => ok(true)),
      setSymbols: vi.fn(async (symbols: unknown) => ok({ symbols })),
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

const saved: MemoryConfig = {
  inputs: 256,
  outputs: 128,
  markers: 1024,
  data16: 1024,
  data32: 0,
  internal16: 1024,
  timers: 64,
  counters: 64,
};

const snapshot = (value: unknown) => JSON.parse(JSON.stringify(value));

async function freshStore() {
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { unsaved } = await import("../../shared/stores/unsaved.svelte");
  const { api } = await import("../../shared/ipc/api");
  const { allocationDraft: draft } = await import("./allocationDraft.svelte");
  /** What the view does when it is mounted. */
  const open = () => draft.sync(plc.memoryConfig);
  await plc.refreshMemoryConfig();
  return { plc, unsaved, api: vi.mocked(api), draft, open };
}

/** The view as it would be rendered now. */
async function viewHtml() {
  // Imported after `resetModules`, so that renderer and view share one runtime.
  const { render } = await import("svelte/server");
  const { default: View } = await import("./MemoryAllocationView.svelte");
  return render(View).body.replace(/<!--.*?-->/g, "");
}

const button = (html: string, label: string) =>
  new RegExp(`<button([^>]*)>\\s*${label}\\s*</button>`).exec(html)?.[1];

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
  backend.config = { ...saved };
});

describe("the allocation draft", () => {
  it("is clean before the view was ever opened, and shows the backend values after", async () => {
    const { plc, unsaved, draft, open } = await freshStore();

    expect(plc.memoryConfig).toEqual(saved);
    expect(unsaved.anyDirty).toBe(false);

    open();

    expect(snapshot(draft.values)).toEqual(saved);
    expect(unsaved.anyDirty).toBe(false);
  });

  it("keeps an edit for the next visit and says that it is not saved", async () => {
    const { plc, unsaved, draft, open } = await freshStore();
    open();
    draft.values.inputs = 300;

    plc.setView("ladder");
    await plc.refreshMemoryConfig();
    plc.setView("math");
    open();

    expect(draft.values.inputs).toBe(300);
    expect(unsaved.anyDirty).toBe(true);
    const html = await viewHtml();
    expect(html).toContain('value="300"');
    expect(html).toContain('role="status"');
    expect(html).toContain(
      "Unsaved changes: the saved allocation stays in use until you press Save."
    );
    expect(button(html, "Save")).not.toContain("disabled");
    expect(button(html, "Revert")).not.toContain("disabled");
  });

  it("shows no bar without an edit", async () => {
    const { open } = await freshStore();
    open();

    const html = await viewHtml();

    expect(html).toContain('value="256"');
    expect(html).not.toContain('role="status"');
    expect(button(html, "Save")).toContain("disabled");
  });

  it("takes another configuration from the backend and is clean", async () => {
    const { plc, unsaved, draft, open } = await freshStore();
    open();
    draft.values.inputs = 300;
    backend.config = { ...saved, outputs: 64 };

    await plc.refreshMemoryConfig();
    open();

    expect(snapshot(draft.values)).toEqual({ ...saved, outputs: 64 });
    expect(unsaved.anyDirty).toBe(false);
  });

  it("ignores the key order of the configuration", async () => {
    const { plc, unsaved, draft, open } = await freshStore();
    open();
    const reordered = Object.fromEntries(Object.entries(saved).reverse()) as unknown as MemoryConfig;

    draft.values = { ...reordered };
    expect(unsaved.anyDirty).toBe(false);

    draft.values.inputs = 300;
    plc.memoryConfig = reordered;
    open();

    expect(draft.values.inputs).toBe(300);
  });

  it("counts an emptied field as a change that cannot be saved", async () => {
    const { unsaved, draft, open } = await freshStore();
    open();

    draft.values.inputs = null;

    expect(unsaved.anyDirty).toBe(true);
    const html = await viewHtml();
    expect(html).toContain('role="status"');
    expect(button(html, "Save")).toContain("disabled");
    expect(button(html, "Revert")).not.toContain("disabled");
  });
});

describe("Save", () => {
  it("keeps the edit when the backend refuses", async () => {
    const { plc, unsaved, api, draft, open } = await freshStore();
    open();
    draft.values.inputs = 300;
    api.setMemoryConfig.mockResolvedValueOnce({ ok: false, error: "pool exceeded" });

    expect(await draft.save()).toBe("pool exceeded");
    open();

    expect(plc.message).toBe("pool exceeded");
    expect(draft.values.inputs).toBe(300);
    expect(unsaved.anyDirty).toBe(true);
  });

  it("leaves a clean draft", async () => {
    const { plc, unsaved, draft, open } = await freshStore();
    open();
    draft.values.inputs = 300;

    expect(await draft.save()).toBeNull();
    open();

    expect(plc.memoryConfig.inputs).toBe(300);
    expect(draft.values.inputs).toBe(300);
    expect(unsaved.anyDirty).toBe(false);
  });
});

describe("Water Tank with an edited allocation", () => {
  it("does not ask about it and does not touch it", async () => {
    const { plc, unsaved, api, draft, open } = await freshStore();
    open();
    draft.values.inputs = 300;

    const done = plc.loadWaterTank();
    expect(unsaved.question).toBeNull();
    await done;

    expect(api.updateProgram).toHaveBeenCalledOnce();
    expect(api.setMemoryConfig).not.toHaveBeenCalled();
    expect(draft.values.inputs).toBe(300);
    expect(unsaved.anyDirty).toBe(true);
  });
});
