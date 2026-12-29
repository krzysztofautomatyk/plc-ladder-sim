/**
 * Unsaved edits in the Modbus TCP view survive every server action, and a real
 * change on the backend still reaches the view. Effects do not run in this test
 * environment (Svelte compiles in server mode), so `sync` calls the two draft
 * methods the way the effects in the view do.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModbusMapEntry, ModbusMapSnapshot, ModbusStatus } from "../../shared/types";
import { createWaterTankModbusMap } from "../../shared/samples/waterTankModbusMap";
import type { ModbusDraft } from "./modbusDraft.svelte";

const backend = vi.hoisted(() => {
  const state = {
    status: {} as ModbusStatus,
    map: {} as ModbusMapSnapshot,
  };
  const rule: ModbusMapEntry = {
    id: "map_1",
    enabled: true,
    mapping_type: "direct",
    symbol_name: "Start",
    plc_area: "coil",
    plc_start: 0,
    plc_bit_offset: 0,
    modbus_table: "coil",
    modbus_start: 0,
    length: 1,
    is_write_protected: true,
    comment: "",
  };
  const reset = () => {
    state.status = {
      enabled: false,
      running: false,
      port: 5021,
      bind: "127.0.0.1",
      write_enabled: false,
      last_error: "",
    };
    state.map = { entries: [{ ...rule }], identity_fallback: true, write_protect_mode: "strict" };
  };
  return { state, rule, reset };
});

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => {
  const { state } = backend;
  // Tauri always delivers a new object.
  const ok = <T>(data: T) => ({ ok: true, data: structuredClone(data) });
  return {
    api: {
      getModbusStatus: vi.fn(async () => ok(state.status)),
      getModbusMap: vi.fn(async () => ok(state.map)),
      setModbusMap: vi.fn(async (map: ModbusMapSnapshot) => {
        state.map = structuredClone(map);
        return ok(state.map);
      }),
      setModbusPort: vi.fn(async (port: number) => {
        state.status.port = port;
        return ok(state.status);
      }),
      setModbusWriteEnabled: vi.fn(async (allow: boolean) => {
        state.status.write_enabled = allow;
        return ok(state.status);
      }),
      startModbus: vi.fn(async () => {
        state.status.enabled = true;
        state.status.running = true;
        return ok(state.status);
      }),
      stopModbus: vi.fn(async () => {
        state.status.enabled = false;
        state.status.running = false;
        return ok(state.status);
      }),
      // What Water Tank needs besides the Modbus commands.
      updateProgram: vi.fn(async () =>
        ok({ name: "p", version: "1", hash: "hash", instruction_count: 1 })
      ),
      setSymbols: vi.fn(async (symbols: unknown) => ok({ symbols })),
      setHolding: vi.fn(async () => ok(0)),
      setDiscrete: vi.fn(async () => ok(true)),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

/** What the view does when it is mounted. */
async function openView() {
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { api } = await import("../../shared/ipc/api");
  const { ModbusDraft, normalizeEntry } = await import("./modbusDraft.svelte");
  const draft = new ModbusDraft();
  const sync = () => {
    draft.syncPort(plc.modbus.port);
    draft.syncMap(plc.modbusMap);
  };
  await plc.refreshModbus();
  sync();
  return { plc, api: vi.mocked(api), draft, sync, normalizeEntry };
}

type View = Awaited<ReturnType<typeof openView>>;

const shown = (draft: ModbusDraft) =>
  JSON.parse(
    JSON.stringify({
      port: draft.port,
      identity: draft.identity,
      writeMode: draft.writeMode,
      entries: draft.entries,
    })
  );

function editEverything(draft: ModbusDraft) {
  draft.port = 1502;
  draft.identity = false;
  draft.writeMode = "silent_drop";
  draft.entries[0].is_write_protected = false;
}

/** The map as the view builds it for Save map. */
const toSave = ({ draft, normalizeEntry }: View): ModbusMapSnapshot => ({
  entries: draft.entries.map((e) => normalizeEntry(e)),
  identity_fallback: draft.identity,
  write_protect_mode: draft.writeMode,
});

const refused = (error: string) => ({ ok: false, error });

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  backend.reset();
});

describe("opening the view", () => {
  it("shows the backend values", async () => {
    const { draft } = await openView();

    expect(shown(draft)).toEqual({
      port: 5021,
      identity: true,
      writeMode: "strict",
      entries: [backend.rule],
    });
  });
});

describe("unsaved edits", () => {
  it.each([
    {
      action: "Allow SCADA writes",
      act: (v: View) => v.plc.setModbusWriteEnabled(true),
      message: "Modbus writes enabled",
    },
    {
      action: "Enable Modbus",
      act: (v: View) => v.plc.startModbus(),
      message: "Modbus ON · port 5021",
    },
    {
      action: "Disable Modbus",
      act: (v: View) => v.plc.stopModbus(),
      message: "Modbus OFF",
    },
    {
      action: "refused Allow SCADA writes",
      act: (v: View) => {
        v.api.setModbusWriteEnabled.mockResolvedValueOnce(refused("writes refused"));
        return v.plc.setModbusWriteEnabled(true);
      },
      message: "writes refused",
    },
    {
      action: "refused Enable Modbus",
      act: (v: View) => {
        v.api.startModbus.mockResolvedValueOnce(refused("port busy"));
        return v.plc.startModbus();
      },
      message: "port busy",
    },
    {
      action: "refused Apply port",
      act: (v: View) => {
        v.api.setModbusPort.mockResolvedValueOnce(refused("port refused"));
        return v.plc.setModbusPort(1502);
      },
      message: "port refused",
    },
    {
      action: "refused Save map",
      act: (v: View) => {
        v.api.setModbusMap.mockResolvedValueOnce(refused("overlap"));
        return v.plc.saveModbusMap(toSave(v));
      },
      message: "overlap",
    },
  ])("stay after $action", async ({ act, message }) => {
    const view = await openView();
    editEverything(view.draft);
    const edited = shown(view.draft);

    await act(view);
    view.sync();

    expect(view.plc.message).toBe(message);
    expect(shown(view.draft)).toEqual(edited);
  });
});

describe("a change on the backend", () => {
  it("shows another map and keeps the typed port", async () => {
    const { plc, draft, sync, normalizeEntry } = await openView();
    editEverything(draft);
    backend.state.map = createWaterTankModbusMap();

    await plc.refreshModbus();
    sync();

    const waterTank = createWaterTankModbusMap();
    expect(shown(draft)).toEqual({
      port: 1502,
      identity: waterTank.identity_fallback,
      writeMode: waterTank.write_protect_mode,
      entries: waterTank.entries.map((e) => normalizeEntry(e)),
    });
  });

  it("shows another port and keeps the edited map", async () => {
    const { plc, draft, sync } = await openView();
    editEverything(draft);
    const edited = shown(draft);
    backend.state.status.port = 1600;

    await plc.refreshModbus();
    sync();

    expect(shown(draft)).toEqual({ ...edited, port: 1600 });
  });
});

describe("after a successful action", () => {
  it("shows the saved map, also when the backend answers with the old content", async () => {
    const view = await openView();
    const { plc, api, draft, sync } = view;
    const before = shown(draft);
    editEverything(draft);
    api.setModbusMap.mockResolvedValueOnce({
      ok: true,
      data: structuredClone(backend.state.map),
    });

    expect(await plc.saveModbusMap(toSave(view))).toBeNull();
    draft.loadMap(plc.modbusMap);
    sync();

    expect(shown(draft)).toEqual({ ...before, port: 1502 });
  });

  it("shows the port again after Apply port with the port that the server already has", async () => {
    const { plc, draft, sync } = await openView();
    draft.port = null;

    await plc.setModbusPort(5021);
    draft.loadPort(plc.modbus.port);
    sync();

    expect(plc.message).toBe("Modbus port → 5021");
    expect(draft.port).toBe(5021);
  });
});

describe("leaving the view", () => {
  /** A mount of the view: the shared draft gets the current backend values. */
  async function mountShared() {
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { modbusDraft: draft } = await import("./modbusDraft.svelte");
    const mount = () => {
      draft.syncPort(plc.modbus.port);
      draft.syncMap(plc.modbusMap);
    };
    await plc.refreshModbus();
    mount();
    return { plc, draft, mount };
  }

  it("keeps the edits for the next visit", async () => {
    const { plc, draft, mount } = await mountShared();
    editEverything(draft);
    const edited = shown(draft);

    plc.setView("ladder");
    await plc.refreshModbus();
    plc.setView("modbus");
    mount();

    expect(shown(draft)).toEqual(edited);
    expect(draft.isMapDirty(plc.modbusMap)).toBe(true);
  });

  it("shows a map that changed in the meantime", async () => {
    const { plc, draft, mount } = await mountShared();
    editEverything(draft);
    backend.state.map = createWaterTankModbusMap();

    await plc.refreshModbus();
    mount();

    expect(draft.entries.length).toBe(createWaterTankModbusMap().entries.length);
    expect(draft.isMapDirty(plc.modbusMap)).toBe(false);
  });
});

describe("unsaved map marker", () => {
  it.each([
    { part: "a rule", edit: (d: ModbusDraft) => (d.entries[0].is_write_protected = false) },
    { part: "the write mode", edit: (d: ModbusDraft) => (d.writeMode = "silent_drop") },
    { part: "identity fallback", edit: (d: ModbusDraft) => (d.identity = false) },
  ])("is set by editing $part and cleared by saving", async ({ edit }) => {
    const view = await openView();
    const { plc, draft } = view;
    expect(draft.isMapDirty(plc.modbusMap)).toBe(false);

    edit(draft);
    expect(draft.isMapDirty(plc.modbusMap)).toBe(true);

    await plc.saveModbusMap(toSave(view));
    draft.loadMap(plc.modbusMap);
    expect(draft.isMapDirty(plc.modbusMap)).toBe(false);
  });

  it("ignores the port, which has its own Apply button", async () => {
    const { plc, draft } = await openView();

    draft.port = 1502;

    expect(draft.isMapDirty(plc.modbusMap)).toBe(false);
  });
});

describe("the one question about unsaved edits", () => {
  const MAP = "Mapa Modbus (niezapisana)";

  /** The shared draft, which is the one the guard knows. */
  async function shared() {
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { unsaved } = await import("../../shared/stores/unsaved.svelte");
    const { modbusDraft: draft, normalizeEntry } = await import("./modbusDraft.svelte");
    const mount = () => {
      draft.syncPort(plc.modbus.port);
      draft.syncMap(plc.modbusMap);
    };
    /** The draft holds exactly the map of the store. */
    const expectStoreMap = () => {
      expect(shown(draft).entries).toEqual(plc.modbusMap.entries.map((e) => normalizeEntry(e)));
      expect(draft.identity).toBe(plc.modbusMap.identity_fallback);
      expect(draft.writeMode).toBe(plc.modbusMap.write_protect_mode);
    };
    await plc.refreshModbus();
    return { plc, unsaved, draft, mount, expectStoreMap, normalizeEntry };
  }

  it("ignores a view that was never opened, and a typed port", async () => {
    const { plc, unsaved, draft, mount } = await shared();

    expect(plc.modbusMap.entries).toHaveLength(1);
    expect(unsaved.anyDirty).toBe(false);

    mount();
    draft.port = 1502;

    expect(unsaved.anyDirty).toBe(false);
  });

  it("does not ask about a saved map and then follows Water Tank", async () => {
    const { plc, unsaved, draft, mount, expectStoreMap, normalizeEntry } = await shared();
    mount();
    draft.entries[0].comment = "mine";
    await plc.saveModbusMap({
      entries: draft.entries.map((e) => normalizeEntry(e)),
      identity_fallback: draft.identity,
      write_protect_mode: draft.writeMode,
    });
    draft.loadMap(plc.modbusMap);
    plc.setView("ladder");

    const done = plc.loadWaterTank();
    expect(unsaved.question).toBeNull();
    await done;

    expect(plc.modbusMap.entries.length).toBe(createWaterTankModbusMap().entries.length);
    expectStoreMap();
    expect(unsaved.anyDirty).toBe(false);
  });

  it.each([
    { action: "Water Tank", act: (v: Awaited<ReturnType<typeof shared>>) => v.plc.loadWaterTank() },
    {
      action: "Mapa rejestrów",
      act: (v: Awaited<ReturnType<typeof shared>>) => v.plc.applyWaterTankMap(),
    },
  ])(
    "shows the store map after Discard changes for $action, also with equal content",
    async ({ act }) => {
      backend.state.map = createWaterTankModbusMap();
      const view = await shared();
      const { unsaved, draft, mount, expectStoreMap } = view;
      mount();
      draft.entries[0].comment = "mine";

      const done = act(view);
      expect(unsaved.question).toEqual([MAP]);
      unsaved.answer(true);
      await done;

      expectStoreMap();
      expect(unsaved.anyDirty).toBe(false);
    }
  );

  it("does not ask about the map while SCADA writes are on, and keeps the edit", async () => {
    const { plc, unsaved, draft, mount } = await shared();
    await plc.setModbusWriteEnabled(true);
    mount();
    draft.entries[0].comment = "mine";

    const done = plc.loadWaterTank();
    expect(unsaved.question).toBeNull();
    await done;
    mount();

    expect(draft.entries[0].comment).toBe("mine");
    expect(unsaved.anyDirty).toBe(true);
  });
});
