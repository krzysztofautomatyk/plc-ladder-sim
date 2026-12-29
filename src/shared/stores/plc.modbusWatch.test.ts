/**
 * The window asks about the Modbus server on its own clock: a server that cannot
 * accept connections makes no event.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CommandResult, ModbusStatus } from "../types";

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => ({
  api: { getModbusStatus: vi.fn(), stopModbus: vi.fn() },
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

type Answer = CommandResult<ModbusStatus>;

const FULL = "cannot accept new connections: Too many open files (os error 24)";

const status = (over: Partial<ModbusStatus> = {}): ModbusStatus => ({
  enabled: true,
  running: true,
  port: 5020,
  bind: "127.0.0.1",
  write_enabled: false,
  last_error: "",
  ...over,
});

const answer = (over: Partial<ModbusStatus> = {}): Answer => ({ ok: true, data: status(over) });

const openStores: Array<() => void> = [];

/** A store on a fake clock that knows the server as running. It is not asking yet. */
async function freshStore() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../ipc/api");
  vi.useFakeTimers();
  openStores.push(() => plc.destroy());
  plc.modbus = status();
  plc.message = "Simulation RUN";
  const ask = vi.mocked(api.getModbusStatus);
  ask.mockResolvedValue(answer());
  return { plc, ask, stop: vi.mocked(api.stopModbus) };
}

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
});

afterEach(() => {
  openStores.splice(0).forEach((close) => close());
  vi.useRealTimers();
});

describe("watchModbus", () => {
  it("shows a problem of the server and its end without a click", async () => {
    const { plc, ask } = await freshStore();
    plc.watchModbus();

    ask.mockResolvedValue(answer({ last_error: FULL }));
    await vi.advanceTimersByTimeAsync(1000);
    expect(plc.modbus).toEqual(status({ last_error: FULL }));
    expect(plc.message).toBe(`Modbus: ${FULL}`);

    ask.mockResolvedValue(answer());
    await vi.advanceTimersByTimeAsync(1000);
    expect(plc.modbus).toEqual(status());
    expect(plc.message).toBe("Modbus: accepting connections again");
  });

  it("shows a server that has stopped", async () => {
    const { plc, ask } = await freshStore();
    plc.watchModbus();

    ask.mockResolvedValue(answer({ running: false }));
    await vi.advanceTimersByTimeAsync(1000);

    expect(plc.modbus.running).toBe(false);
  });

  it("writes one message for one problem and leaves later messages alone", async () => {
    const { plc, ask } = await freshStore();
    ask.mockResolvedValue(answer({ last_error: FULL }));
    plc.watchModbus();
    await vi.advanceTimersByTimeAsync(1000);

    plc.message = "Symbols saved";
    await vi.advanceTimersByTimeAsync(3000);
    expect(plc.message).toBe("Symbols saved");

    ask.mockResolvedValue(answer());
    await vi.advanceTimersByTimeAsync(1000);
    expect(plc.message).toBe("Symbols saved");
  });

  it("drops an answer older than what a click has done", async () => {
    const { plc, ask, stop } = await freshStore();
    plc.watchModbus();
    let reply!: (value: Answer) => void;
    ask.mockReturnValueOnce(new Promise<Answer>((resolve) => (reply = resolve)));
    await vi.advanceTimersByTimeAsync(1000);

    const stopped = { enabled: false, running: false };
    stop.mockResolvedValue(answer(stopped));
    await plc.stopModbus();
    reply(answer({ last_error: FULL }));
    await vi.advanceTimersByTimeAsync(0);

    expect(plc.modbus).toEqual(status(stopped));
    expect(plc.message).toBe("Modbus OFF");
  });

  it("keeps one request in flight and the last state when a request fails", async () => {
    const { plc, ask } = await freshStore();
    plc.watchModbus();
    let reply!: (value: Answer) => void;
    ask.mockReturnValueOnce(new Promise<Answer>((resolve) => (reply = resolve)));

    await vi.advanceTimersByTimeAsync(5000);
    expect(ask).toHaveBeenCalledTimes(1);

    reply({ ok: false, error: "IPC gone" });
    await vi.advanceTimersByTimeAsync(1000);
    expect(ask).toHaveBeenCalledTimes(2);
    expect(plc.modbus).toEqual(status());
    expect(plc.message).toBe("Simulation RUN");
  });

  it("stops asking after destroy", async () => {
    const { plc, ask } = await freshStore();
    plc.watchModbus();

    plc.destroy();
    await vi.advanceTimersByTimeAsync(5000);

    expect(ask).not.toHaveBeenCalled();
  });
});
