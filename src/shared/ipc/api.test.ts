/**
 * api.ts picks the backend by environment: the mock outside Tauri, IPC inside
 * it. A failed IPC call must stay visible and never turn into mock data.
 *
 * The real `@tauri-apps/api/core` is used; only the globals it reads are stubbed.
 */
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "./api";
import { createDemoProgram } from "../samples/demoProgram";

const warn = vi.fn<(...args: unknown[]) => void>();

beforeEach(() => {
  warn.mockReset();
  vi.spyOn(console, "warn").mockImplementation(warn);
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("in a browser", () => {
  beforeEach(() => {
    vi.stubGlobal("window", {});
  });

  it("answers get_status from the mock", async () => {
    const res = await api.getStatus();

    expect(res.ok).toBe(true);
    expect(res.data?.program_hash).toBe("mock");
  });

  it("answers a command without its own mock with null data", async () => {
    const res = await api.updateProgram(createDemoProgram());

    expect(res).toEqual({ ok: true, data: null });
  });

  it("answers get_memory_snapshot with an error", async () => {
    const res = await api.getMemory();

    expect(res.ok).toBe(false);
    expect(res.data).toBeUndefined();
    expect(res.error).toContain("browser");
    // The store asks twice a second, so this answer is not logged.
    expect(warn).not.toHaveBeenCalled();
  });

  it("answers get_modbus_status with a stopped server", async () => {
    const res = await api.getModbusStatus();

    expect(res.data).toMatchObject({ enabled: false, running: false, last_error: "" });
    // The store asks every second, so this answer is not logged.
    expect(warn).not.toHaveBeenCalled();
  });

  it("answers get_audit_status with a log that has no problem", async () => {
    const res = await api.getAuditStatus();

    expect(res).toEqual({
      ok: true,
      data: { path: null, problem: null, checked: false, break_line: null, unsaved: 0, outage: 0 },
    });
    // The store asks every second, so this answer is not logged.
    expect(warn).not.toHaveBeenCalled();
  });
});

describe("the commands", () => {
  it("are all registered in the backend", () => {
    const backend = readFileSync("src-tauri/src/lib.rs", "utf8");
    const registered = new Set([...backend.matchAll(/commands::(\w+)/g)].map((m) => m[1]));
    const asked = [
      ...readFileSync("src/shared/ipc/api.ts", "utf8").matchAll(/invoke<[^(]*>\("(\w+)"/g),
    ].map((m) => m[1]);

    expect(asked).toHaveLength(Object.keys(api).length);
    expect(asked.filter((name) => !registered.has(name))).toEqual([]);
  });
});

describe("in Tauri", () => {
  const ipc = vi.fn<(cmd: string, args?: unknown) => Promise<unknown>>();

  beforeEach(() => {
    ipc.mockReset();
    vi.stubGlobal("isTauri", true);
    vi.stubGlobal("window", { __TAURI_INTERNALS__: { invoke: ipc } });
  });

  it("passes the command to IPC and returns the backend answer unchanged", async () => {
    const answer = { ok: true, data: 40 };
    ipc.mockResolvedValueOnce(answer);

    const res = await api.setCycleMs(40);

    expect(res).toBe(answer);
    expect(ipc.mock.calls[0].slice(0, 2)).toEqual(["set_cycle_ms", { cycleMs: 40 }]);
    expect(warn).not.toHaveBeenCalled();
  });

  it("names a multi-word argument in camelCase, as Tauri requires", async () => {
    ipc.mockResolvedValueOnce({ ok: true, data: null });

    await api.importBytecode("00ff");

    expect(ipc.mock.calls[0].slice(0, 2)).toEqual([
      "import_program_bytecode",
      { hexData: "00ff" },
    ]);
  });

  it.each([
    { label: "an Error", rejection: new Error("state poisoned"), error: "state poisoned" },
    { label: "a string", rejection: "invalid args", error: "invalid args" },
    {
      label: "an error that names __TAURI__",
      rejection: new Error("__TAURI__ bridge lost"),
      error: "__TAURI__ bridge lost",
    },
    {
      label: "an error that says not available",
      rejection: "command not available",
      error: "command not available",
    },
  ])("reports $label as a failure", async ({ rejection, error }) => {
    ipc.mockRejectedValueOnce(rejection);

    const res = await api.getStatus();

    expect(res).toEqual({ ok: false, error });
    expect(warn).not.toHaveBeenCalled();
  });

  it("fails without data when the IPC bridge is missing", async () => {
    vi.stubGlobal("window", {});

    const res = await api.getStatus();

    expect(res.ok).toBe(false);
    expect(res.data).toBeUndefined();
    expect(warn).not.toHaveBeenCalled();
  });
});
