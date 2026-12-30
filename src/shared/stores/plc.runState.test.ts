/**
 * The window must show what the engine does, whatever the order in which the
 * command replies and the scan events arrive.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  CommandResult,
  MemorySnapshot,
  PlcRunState,
  ScanTickEvent,
  SimStatus,
} from "../types";

/** The handlers the store registered, so a test can deliver events in any order. */
const events = vi.hoisted(() => {
  const none = (_payload: unknown): void => {};
  return { tick: none, memory: none, fault: none };
});

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => {
  const unused = () => vi.fn(async () => ({ ok: false, error: "not mocked" }));
  return {
    api: {
      getStatus: unused(),
      getMemory: unused(),
      getMemoryConfig: unused(),
      getSymbols: unused(),
      setSymbols: unused(),
      getModbusStatus: unused(),
      getModbusMap: unused(),
      setModbusMap: unused(),
      setHolding: unused(),
      setDiscrete: unused(),
      setCoil: unused(),
      start: unused(),
      stop: unused(),
      resetMemory: unused(),
      setCycleMs: unused(),
      updateProgram: vi.fn(async () => ({
        ok: true,
        data: { name: "P", hash: "hash", version: "1.0.0", instruction_count: 3 },
      })),
    },
    listenScanTick: vi.fn(async (handler: (payload: unknown) => void) => {
      events.tick = handler;
      return () => {};
    }),
    listenMemory: vi.fn(async (handler: (payload: unknown) => void) => {
      events.memory = handler;
      return () => {};
    }),
    listenFault: vi.fn(async (handler: (payload: unknown) => void) => {
      events.fault = handler;
      return () => {};
    }),
  };
});

interface Fault {
  fault_code: number;
  fault_message: string;
}

const noFault: Fault = { fault_code: 0, fault_message: "" };
const boom: Fault = { fault_code: 3, fault_message: "divide by zero" };
const boomText = "FAULT 3: divide by zero. Outputs Q cleared: fix the cause and press RUN.";

const status = (over: Partial<SimStatus> = {}): SimStatus => ({
  running: false,
  run_state: "stop",
  cycle_ms: 20,
  scan_count: 0,
  last_scan_us: 0,
  program_hash: "hash",
  program_version: "1.0.0",
  modbus_port: 5020,
  modbus_enabled: false,
  modbus_running: false,
  modbus_error: "",
  ...noFault,
  ...over,
});

const tick = (run_state: PlcRunState, scan_count: number, fault = noFault): ScanTickEvent => ({
  scan_count,
  last_scan_us: 10,
  cycle_ms: 20,
  run_state,
  active_elements: run_state === "run" ? ["c1"] : [],
  active_rungs: run_state === "run" ? ["r1"] : [],
  ...fault,
});

const image = (
  run_state: PlcRunState,
  scan_count: number,
  outputs: number[] = [],
  fault = noFault
): MemorySnapshot => ({
  coils: Array.from({ length: 256 }, (_, i) => outputs.includes(i)),
  discrete_inputs: [],
  holding_registers: [],
  input_registers: [],
  memory_bits: [],
  memory_words: [],
  run_state,
  scan_count,
  last_scan_us: 10,
  cycle_ms: 20,
  program_hash: "hash",
  program_version: "1.0.0",
  ...fault,
});

const running = (scan_count = 0) => status({ running: true, run_state: "run", scan_count });
const reply = (data: SimStatus): CommandResult<SimStatus> => ({ ok: true, data });

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

const openStores: Array<() => void> = [];

/** A started store (listeners registered) that shows a stopped engine. */
async function freshStore(beforeInit: () => void = () => {}) {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../ipc/api");
  beforeInit();
  await plc.init();
  openStores.push(() => plc.destroy());
  plc.status = status();
  plc.message = "";
  return { plc, api: vi.mocked(api) };
}

type Store = Awaited<ReturnType<typeof freshStore>>;

beforeEach(() => {
  vi.resetModules();
  // Also drops the answers that a test left on a mock.
  vi.resetAllMocks();
});

afterEach(() => {
  for (const close of openStores.splice(0)) close();
  vi.useRealTimers();
});

describe("RUN", () => {
  it("does not start and keeps the compile error when the program does not compile", async () => {
    const { plc, api } = await freshStore();
    api.updateProgram.mockResolvedValueOnce({ ok: false, error: "timer T0 used twice" });

    await plc.start();

    expect(api.start).not.toHaveBeenCalled();
    expect(plc.message).toBe("timer T0 used twice. Not loaded: fix the program and press RUN.");
    expect(plc.status).toEqual(status());

    api.updateProgram.mockResolvedValueOnce({ ok: false });
    await plc.start();

    expect(api.start).not.toHaveBeenCalled();
    expect(plc.message).toBe("Program not loaded. Press RUN again or restart the app.");
  });

  const orders = [
    { order: "events before the reply", before: ["tick", "fault"], after: [] },
    { order: "events after the reply", before: [], after: ["tick", "fault"] },
    { order: "reply between the tick and the fault event", before: ["tick"], after: ["fault"] },
  ] as const;
  const replies = [
    { says: "run", data: running() },
    { says: "fault and running", data: status({ running: true, run_state: "fault", ...boom }) },
  ];

  it.each(orders.flatMap((o) => replies.map((r) => ({ ...o, ...r }))))(
    "ends in FAULT whatever the order of start reply and fault events: $order, reply says $says",
    async ({ before, after, data }) => {
      const { plc, api } = await freshStore();
      const answer = deferred<CommandResult<SimStatus>>();
      api.start.mockReturnValueOnce(answer.promise);
      const started = plc.start();
      await vi.waitFor(() => expect(api.start).toHaveBeenCalled());

      for (const name of before) events[name](tick("fault", 0, boom));
      answer.resolve(reply(data));
      await started;
      for (const name of after) events[name](tick("fault", 0, boom));

      expect(plc.status).toMatchObject({ running: false, run_state: "fault", ...boom });
      expect(plc.message).toBe(boomText);
    }
  );

  it("clears the previous fault on a successful RUN", async () => {
    const { plc, api } = await freshStore();
    events.tick(tick("fault", 0, boom));
    events.fault(tick("fault", 0, boom));
    // The browser mock answers without data; only `ok` decides.
    api.updateProgram.mockResolvedValueOnce({ ok: true, data: null });
    api.start.mockResolvedValueOnce(reply(running()));

    await plc.start();

    expect(plc.message).toBe("Simulation RUN");
    expect(plc.status).toMatchObject({ running: true, run_state: "run", ...noFault });
  });
});

describe("late scan events", () => {
  type Leave = (store: Store) => void | Promise<void>;
  const stopReply: Leave = async ({ plc, api }) => {
    api.stop.mockResolvedValueOnce(reply(status({ scan_count: 7 })));
    await plc.stop();
  };
  const stopTick: Leave = () => {
    events.tick(tick("stop", 7));
  };
  const faultEvents: Leave = () => {
    events.tick(tick("fault", 7, boom));
    events.memory(image("fault", 7, [], boom));
    events.fault(tick("fault", 7, boom));
  };

  it.each<[string, PlcRunState, Leave]>([
    ["the STOP reply", "stop", stopReply],
    ["the final STOP tick", "stop", stopTick],
    ["the FAULT events", "fault", faultEvents],
  ])("ignores a late run tick and image after %s", async (_after, run_state, leaveRun) => {
    const store = await freshStore();
    const { plc } = store;
    events.tick(tick("run", 7));
    await leaveRun(store);

    events.tick(tick("run", 7));
    events.memory(image("run", 7, [0]));

    expect(plc.status).toMatchObject({ running: false, run_state });
    expect(plc.memory.coils[0]).toBe(false);
    expect([...plc.activeElements]).toEqual([]);
    expect([...plc.activeRungs]).toEqual([]);
  });

  it("shows a run that the store did not start", async () => {
    const { plc, api } = await freshStore();
    events.tick(tick("run", 7));
    api.stop.mockResolvedValueOnce(reply(status({ scan_count: 7 })));
    await plc.stop();

    events.tick(tick("run", 8));
    events.memory(image("run", 8, [0]));

    expect(plc.status).toMatchObject({ running: true, run_state: "run", scan_count: 8 });
    expect(plc.memory.coils[0]).toBe(true);
    expect([...plc.activeElements]).toEqual(["c1"]);
    expect(api.start).not.toHaveBeenCalled();
  });

  it("shows a run started after Reset I/O cleared the scan counter", async () => {
    const { plc, api } = await freshStore();
    events.tick(tick("fault", 900, boom));
    events.fault(tick("fault", 900, boom));
    api.resetMemory.mockResolvedValueOnce({ ok: true, data: image("stop", 0) });

    await plc.resetMemory();

    expect(plc.message).toBe("Process image reset");
    expect(plc.status).toMatchObject({
      running: false,
      run_state: "stop",
      scan_count: 0,
      ...noFault,
    });

    events.tick(tick("run", 1));

    expect(plc.status).toMatchObject({ running: true, run_state: "run" });
  });

  it("stays in RUN when the old stop tick arrives after the reply to a new start", async () => {
    const { plc, api } = await freshStore();
    events.tick(tick("run", 7));
    api.stop.mockResolvedValueOnce(reply(status({ scan_count: 7 })));
    await plc.stop();
    api.start.mockResolvedValueOnce(reply(running(7)));
    await plc.start();

    events.tick(tick("stop", 7));
    events.tick(tick("run", 8));

    expect(plc.status).toMatchObject({ running: true, run_state: "run", scan_count: 8 });
  });
});

describe("messages", () => {
  it("keeps the fault message when STOP finds the engine in FAULT", async () => {
    const { plc, api } = await freshStore();
    api.stop.mockResolvedValueOnce(
      reply(status({ running: true, run_state: "fault", ...boom }))
    );

    await plc.stop();

    expect(plc.message).toBe(boomText);
    expect(plc.status).toMatchObject({ running: false, run_state: "fault" });
  });

  it("says that the previous program keeps running when an edit does not compile in RUN", async () => {
    const { plc, api } = await freshStore();
    events.tick(tick("run", 7));
    api.updateProgram.mockResolvedValueOnce({ ok: false, error: "timer T0 used twice" });

    await plc.pushProgram();

    expect(plc.message).toBe(
      "timer T0 used twice. Not loaded, previous program still running: fix it and apply again."
    );

    api.updateProgram.mockResolvedValueOnce({ ok: false });
    await plc.pushProgram();

    expect(plc.message).toBe(
      "Program not loaded, previous program still running. Apply again or restart the app."
    );
  });

  it("names the next step when RUN or STOP is refused", async () => {
    const { plc, api } = await freshStore();
    const run = "Simulation not started. Press RUN again or restart the app.";
    const stop = "Simulation not stopped. Press STOP again or close the app.";

    api.start.mockResolvedValueOnce({ ok: false, error: "refused" });
    await plc.start();
    expect(plc.message).toBe(`${run} (refused)`);

    api.start.mockResolvedValueOnce({ ok: false });
    await plc.start();
    expect(plc.message).toBe(run);

    api.stop.mockResolvedValueOnce({ ok: false, error: "refused" });
    await plc.stop();
    expect(plc.message).toBe(`${stop} (refused)`);

    api.stop.mockResolvedValueOnce({ ok: false });
    await plc.stop();
    expect(plc.message).toBe(stop);
  });

  it("tells how to recover from a runtime failure", async () => {
    const { plc } = await freshStore();
    const failure = { fault_code: 100, fault_message: "runtime: boom" };

    events.tick(tick("fault", 0, failure));
    events.fault(tick("fault", 0, failure));

    expect(plc.message).toBe(
      "FAULT 100: runtime: boom. Outputs Q cleared: press RUN again or restart the app."
    );
  });
});

describe("scan cycle", () => {
  it("shows the time that the engine accepted", async () => {
    const { plc, api } = await freshStore();
    api.setCycleMs.mockResolvedValueOnce({ ok: true, data: 100 });

    await plc.setCycle(500);

    expect(plc.cycleMs).toBe(100);
  });

  it("goes back to the engine's time and says so when the change is refused", async () => {
    const { plc, api } = await freshStore();
    api.setCycleMs.mockResolvedValueOnce({ ok: false, error: "invalid args" });

    await plc.setCycle(50);

    expect(plc.cycleMs).toBe(20);
    expect(plc.message).toBe("Cycle time not changed, still 20 ms. (invalid args)");
  });
});

describe("fault banner", () => {
  it("shows the whole fault text for as long as the engine is in FAULT", async () => {
    const { plc, api } = await freshStore();
    expect(plc.faultBanner).toBeNull();

    events.tick(tick("fault", 0, boom));
    // Another message in the bar does not take the banner away.
    plc.message = "Imported program";
    expect(plc.faultBanner).toBe(boomText);

    api.updateProgram.mockResolvedValueOnce({ ok: true, data: null });
    api.start.mockResolvedValueOnce(reply(running()));
    await plc.start();

    expect(plc.faultBanner).toBeNull();
  });
});

describe("compile error on the networks", () => {
  const refusal = "timer T14 used twice: network 2, element ton_b (first: network 0, element ton_a)";
  const fault = { code: "COMPILE_USED_TWICE", params: { instance: "timer T14", network: "2", element: "ton_b", firstNetwork: "0", firstElement: "ton_a" } };

  it("marks the networks that the refusal names, until a load succeeds", async () => {
    const { plc, api } = await freshStore();
    const named = [plc.program.rungs[0].id, plc.program.rungs[2].id];
    api.updateProgram.mockResolvedValueOnce({ ok: false, error: refusal, fault });

    await plc.pushProgram();

    expect(plc.compileError?.rungIds).toEqual([named[1], named[0]]);
    expect(plc.compileError?.text).toBe(`${refusal}. Not loaded: fix the program and press RUN.`);

    await plc.pushProgram();

    expect(plc.compileError).toBeNull();
  });

  it("marks nothing when the refused program is not the one in the editor", async () => {
    const { plc, api } = await freshStore();
    api.importJson = vi.fn(async () => ({ ok: false, error: refusal }));
    api.updateProgram.mockResolvedValueOnce({ ok: false, error: refusal });

    await plc.importJsonFile(new File([JSON.stringify(plc.program)], "p.json"));

    expect(plc.message).toBe(`Import failed: ${refusal}`);
    expect(plc.compileError).toBeNull();
  });
});

describe("memory refresh while the engine does not run", () => {
  type Answer = CommandResult<MemorySnapshot>;
  const answer = (data: MemorySnapshot): Answer => ({ ok: true, data });

  /** A stopped store on a fake clock, switched on after the imports. */
  async function idleStore() {
    const store = await freshStore(() => vi.useFakeTimers());
    store.api.getMemory.mockClear();
    return store;
  }

  /** Lets the pending promises settle without reaching the next refresh. */
  const settle = () => vi.advanceTimersByTimeAsync(0);
  const nextRefresh = () => vi.advanceTimersByTimeAsync(500);

  it("reads the memory image every 500 ms while the engine is stopped", async () => {
    const { plc, api } = await idleStore();
    api.getMemory.mockResolvedValue(answer(image("stop", 0, [5])));

    await vi.advanceTimersByTimeAsync(499);
    expect(api.getMemory).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);

    expect(api.getMemory).toHaveBeenCalledExactlyOnceWith(true);
    expect(plc.memory.coils[5]).toBe(true);
    expect(plc.message).toBe("");

    events.tick(tick("fault", 0, boom));
    events.fault(tick("fault", 0, boom));
    api.getMemory.mockResolvedValue(answer(image("fault", 0, [6], boom)));
    await nextRefresh();

    expect(plc.memory.coils[6]).toBe(true);
    expect(plc.status).toMatchObject({ running: false, run_state: "fault" });
    expect(plc.message).toBe(boomText);
  });

  it("does not read in RUN and drops a reply that arrives after RUN", async () => {
    const { plc, api } = await idleStore();
    events.tick(tick("run", 1));
    await vi.advanceTimersByTimeAsync(2000);
    expect(api.getMemory).not.toHaveBeenCalled();

    events.tick(tick("stop", 1));
    const read = deferred<Answer>();
    api.getMemory.mockReturnValueOnce(read.promise);
    await nextRefresh();
    expect(api.getMemory).toHaveBeenCalledOnce();
    events.tick(tick("run", 2));
    read.resolve(answer(image("stop", 1, [5])));
    await settle();

    expect(plc.memory.coils[5]).toBe(false);
    expect(plc.status).toMatchObject({ running: true, run_state: "run" });
  });

  it("keeps one memory read in flight", async () => {
    const { api } = await idleStore();
    const read = deferred<Answer>();
    api.getMemory.mockReturnValue(read.promise);

    await vi.advanceTimersByTimeAsync(2000);

    expect(api.getMemory).toHaveBeenCalledOnce();
    read.resolve(answer(image("stop", 0)));
    await nextRefresh();
    expect(api.getMemory).toHaveBeenCalledTimes(2);
  });

  it("does not undo a force made while a read was in flight", async () => {
    const { plc, api } = await idleStore();
    const read = deferred<Answer>();
    api.getMemory.mockReturnValueOnce(read.promise);
    await nextRefresh();
    api.setCoil.mockResolvedValueOnce({ ok: true, data: true });

    await plc.toggleCoil(5);
    read.resolve(answer(image("stop", 0)));
    await settle();

    expect(api.getMemory).toHaveBeenCalledOnce();
    expect(plc.memory.coils[5]).toBe(true);
  });

  it("drops a memory reply when the status changed while it was in flight", async () => {
    const { plc, api } = await idleStore();
    const read = deferred<Answer>();
    api.getMemory.mockReturnValueOnce(read.promise);
    await nextRefresh();

    events.tick(tick("fault", 0, boom));
    read.resolve(answer(image("run", 5, [0])));
    await settle();

    expect(api.getMemory).toHaveBeenCalledOnce();
    expect(plc.status).toMatchObject({ running: false, run_state: "fault" });
    expect(plc.memory.coils[0]).toBe(false);
  });

  it("notices an outside run after an outside reset", async () => {
    const { plc, api } = await idleStore();
    plc.status = status({ scan_count: 900 });
    events.tick(tick("run", 1));
    events.memory(image("run", 1, [0]));
    expect(plc.status).toMatchObject({ run_state: "stop", scan_count: 900 });
    expect(plc.memory.coils[0]).toBe(false);

    api.getMemory.mockResolvedValue(answer(image("run", 20, [0])));
    await nextRefresh();

    expect(plc.status).toMatchObject({ running: true, run_state: "run", scan_count: 20 });
    expect(plc.memory.coils[0]).toBe(true);
    events.tick(tick("run", 21));
    expect(plc.status).toMatchObject({ run_state: "run", scan_count: 21 });
  });

  it("keeps reading after a failed memory read", async () => {
    const { plc, api } = await idleStore();
    plc.message = "kept";
    const before = plc.memory;
    api.getMemory.mockResolvedValueOnce({ ok: false, error: "refused" });
    api.getMemory.mockResolvedValueOnce(answer(image("stop", 0, [5])));

    await nextRefresh();
    expect(plc.memory).toBe(before);
    expect(plc.message).toBe("kept");
    await nextRefresh();

    expect(plc.memory.coils[5]).toBe(true);
    expect(plc.message).toBe("kept");
  });

  it("stops reading after destroy", async () => {
    const { plc, api } = await idleStore();
    api.getMemory.mockResolvedValue(answer(image("stop", 0)));
    await nextRefresh();
    expect(api.getMemory).toHaveBeenCalledOnce();

    plc.destroy();
    await vi.advanceTimersByTimeAsync(2000);

    expect(api.getMemory).toHaveBeenCalledOnce();
  });
});
