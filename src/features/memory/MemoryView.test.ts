/**
 * Outputs Q in the Memory view: engine events reach the store, the view is
 * rendered on the server, and a click on a bit ends in `set_coil`.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  MemorySnapshot,
  ModbusMapSnapshot,
  PlcRunState,
  PlcSymbol,
  ScanTickEvent,
  SimStatus,
} from "../../shared/types";

/** Handlers the store registered for the engine events. */
const listeners = vi.hoisted(
  () => ({}) as Record<"tick" | "memory" | "fault", (payload: unknown) => void>
);

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => {
  const unused = () => vi.fn(async () => ({ ok: false, error: "not mocked" }));
  const ok = () => vi.fn(async () => ({ ok: true, data: null }));
  const listen = (name: keyof typeof listeners) =>
    vi.fn(async (handler: (payload: unknown) => void) => {
      listeners[name] = handler;
      return () => {};
    });
  return {
    api: {
      getStatus: vi.fn(async () => ({
        ok: true,
        data: {
          running: false,
          run_state: "stop",
          cycle_ms: 20,
          scan_count: 42,
          last_scan_us: 0,
          program_hash: "startup-hash",
          program_version: "0.0.1",
          modbus_port: 5020,
          modbus_enabled: false,
          modbus_running: false,
          modbus_error: "",
          fault_code: 0,
          fault_message: "",
        } satisfies SimStatus,
      })),
      updateProgram: ok(),
      setHolding: ok(),
      setDiscrete: ok(),
      setCoil: ok(),
      setSymbols: vi.fn(async (symbols: PlcSymbol[]) => ({ ok: true, data: { symbols } })),
      getSymbols: unused(),
      getModbusStatus: vi.fn(async () => ({
        ok: true,
        data: {
          enabled: false,
          running: false,
          port: 5020,
          bind: "127.0.0.1",
          write_enabled: false,
          last_error: "",
        },
      })),
      getModbusMap: unused(),
      setModbusMap: vi.fn(async (map: ModbusMapSnapshot) => ({ ok: true, data: map })),
      getMemory: unused(),
      getMemoryConfig: unused(),
    },
    listenScanTick: listen("tick"),
    listenMemory: listen("memory"),
    listenFault: listen("fault"),
  };
});

/** A fresh, initialised store, the view built on it and the mocks behind both. */
async function freshView() {
  // Imported after `resetModules`, so that renderer and view share one runtime.
  const { render } = await import("svelte/server");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { api } = await import("../../shared/ipc/api");
  const { default: MemoryView } = await import("./MemoryView.svelte");
  await plc.init();

  /** The Outputs Q section only: the M section has a "click = force" of its own. */
  const outputs = () => {
    const html = render(MemoryView).body.replace(/<!--.*?-->/g, "");
    const section = html.slice(html.indexOf("Outputs Q"), html.indexOf("Markers M"));
    const bits = (tag: "button" | "span") =>
      [...section.matchAll(new RegExp(`<${tag}([^>]*class="bit[^>]*)>\\s*([01])\\s*</${tag}>`, "g"))].map(
        ([, attributes, text]) => ({
          label: /aria-label="([^"]*)"/.exec(attributes)?.[1],
          pressed: /aria-pressed="([^"]*)"/.exec(attributes)?.[1],
          text,
        })
      );
    return {
      heading: /<span[^>]*>\(([^<]*)\)<\/span>/.exec(section)?.[1],
      buttons: bits("button"),
      spans: bits("span"),
    };
  };

  return { plc, api: vi.mocked(api), outputs };
}

const RANGE = "Q0–Q127 allocated · showing 0–63";

const tick = (run_state: PlcRunState, scan_count: number): ScanTickEvent => ({
  scan_count,
  last_scan_us: 100,
  cycle_ms: 20,
  run_state,
  active_elements: [],
  active_rungs: [],
  fault_code: run_state === "fault" ? 3 : 0,
  fault_message: run_state === "fault" ? "divide by zero" : "",
});

const image = (run_state: PlcRunState, scan_count: number, on: number[] = []): MemorySnapshot => ({
  coils: Array.from({ length: 256 }, (_, i) => on.includes(i)),
  discrete_inputs: Array(256).fill(false),
  holding_registers: Array(256).fill(0),
  input_registers: Array(32).fill(0),
  memory_bits: Array(256).fill(false),
  memory_words: Array(256).fill(0),
  run_state,
  scan_count,
  last_scan_us: 100,
  cycle_ms: 20,
  program_hash: "h",
  program_version: "1",
  fault_code: run_state === "fault" ? 3 : 0,
  fault_message: run_state === "fault" ? "divide by zero" : "",
});

/** What the engine sends after a scan, or when a run ends (same scan count). */
function emit(run_state: PlcRunState, scan_count: number, on: number[] = []) {
  listeners.tick(tick(run_state, scan_count));
  listeners.memory(image(run_state, scan_count, on));
}

let stores: Array<{ destroy: () => void }> = [];

async function view() {
  const built = await freshView();
  stores.push(built.plc);
  return built;
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});

afterEach(() => {
  for (const store of stores) store.destroy();
  stores = [];
});

describe("Outputs Q in the Memory view", () => {
  it("is read-only in RUN", async () => {
    const { outputs } = await view();

    emit("run", 43, [0]);

    const q = outputs();
    expect(q.heading).toBe(RANGE);
    expect(q.buttons).toEqual([]);
    expect(q.spans).toHaveLength(64);
    expect(q.spans[0]?.text).toBe("1");
  });

  it("shows zeros as buttons after STOP and forces the clicked bit", async () => {
    const { plc, api, outputs } = await view();
    emit("run", 43, [0]);

    emit("stop", 43);

    let q = outputs();
    expect(q.heading).toBe(`${RANGE} · click = force`);
    expect(q.spans).toEqual([]);
    expect(q.buttons).toHaveLength(64);
    expect(q.buttons.every((b) => b.pressed === "false" && b.text === "0")).toBe(true);

    await plc.toggleCoil(5);

    expect(api.setCoil).toHaveBeenCalledExactlyOnceWith(5, true);
    q = outputs();
    expect(q.buttons[5]).toEqual({ label: "Q5", pressed: "true", text: "1" });
    expect(q.buttons.filter((b) => b.pressed === "true")).toHaveLength(1);
  });

  it("forces and releases a bit after a FAULT", async () => {
    const { plc, api, outputs } = await view();
    emit("run", 43, [0]);
    emit("fault", 43);

    await plc.toggleCoil(5);
    expect(outputs().buttons[5]).toEqual({ label: "Q5", pressed: "true", text: "1" });

    await plc.toggleCoil(5);
    expect(api.setCoil).toHaveBeenLastCalledWith(5, false);
    expect(outputs().buttons[5]).toEqual({ label: "Q5", pressed: "false", text: "0" });
    expect(outputs().heading).toBe(`${RANGE} · click = force`);
  });

  it("does not write a coil in RUN", async () => {
    const { plc, api } = await view();
    emit("run", 43);

    await plc.toggleCoil(5);

    expect(api.setCoil).not.toHaveBeenCalled();
  });

  it.each([
    { error: "bus error", suffix: " (bus error)" },
    { error: undefined, suffix: "" },
  ])("keeps the bit and says so when set_coil fails: $error", async ({ error, suffix }) => {
    const { plc, api, outputs } = await view();
    api.setCoil.mockResolvedValueOnce({ ok: false, error });

    await plc.toggleCoil(5);

    expect(outputs().buttons[5]).toEqual({ label: "Q5", pressed: "false", text: "0" });
    expect(plc.message).toBe(`Q5 not changed. Click the bit again or restart the app.${suffix}`);
  });

  it("has no Q rows when no output is allocated", async () => {
    const { plc, outputs } = await view();

    plc.memoryConfig = { ...plc.memoryConfig, outputs: 0 };

    const q = outputs();
    expect(q.heading).toBe("none allocated · click = force");
    expect(q.buttons).toEqual([]);
    expect(q.spans).toEqual([]);
  });
});
