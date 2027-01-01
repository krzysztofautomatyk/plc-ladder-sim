import { beforeEach, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { api } from "../shared/ipc/api";
import { plc } from "../shared/stores/plc.svelte";
import { autostart, RETRY_MS } from "./autostart";

const text = readFileSync("programs/siec_pompowni.plcproj", "utf8");
const calls: string[] = [];
const wait = vi.fn(async (ms: number) => void calls.push(`wait ${ms}`));

function spies() {
  const note = <T>(name: string, answer: T) => async () => (calls.push(name), answer);
  vi.spyOn(plc, "importProjectJson").mockImplementation(note("import", true));
  vi.spyOn(plc, "setCycle").mockImplementation(async (ms) => void (calls.push(`cycle ${ms}`), (plc.cycleMs = ms)));
  vi.spyOn(plc, "start").mockImplementation(async () => {
    calls.push("run");
    plc.status = { run_state: "run" } as typeof plc.status;
  });
  vi.spyOn(plc, "setModbusPort").mockImplementation(async (port) => {
    calls.push(`port ${port}`);
    plc.modbus = { ...plc.modbus, port };
  });
  vi.spyOn(plc, "setModbusWriteEnabled").mockImplementation(note("writes", null));
  vi.spyOn(plc, "startModbus").mockImplementation(note("modbus", null));
}

beforeEach(() => {
  vi.restoreAllMocks();
  calls.length = 0;
  plc.status = null;
  spies();
});

it("does nothing unless it is asked for", async () => {
  await autostart(wait);
  expect(calls).toEqual([]);
});

it("loads the project, runs it and opens Modbus last", async () => {
  vi.spyOn(api, "getAutostart").mockResolvedValue({ ok: true, data: { path: "x", text, port: 15020, cycle_ms: 100, retain: "kept.json" } });
  vi.spyOn(api, "restoreRetained").mockImplementation(async () => (calls.push("restore"), { ok: true, data: { restored: false, detail: "no file" } }));
  const told = vi.spyOn(plc, "problem", "set");
  await autostart(wait);
  expect(told).toHaveBeenCalledWith(expect.stringContaining("no file"));
  expect(calls).toEqual(["import", "cycle 100", "restore", "run", "port 15020", "writes", "modbus"]);
});

it("keeps trying while a file is not there or a port is busy", async () => {
  const ask = vi.spyOn(api, "getAutostart").mockResolvedValue({ ok: true, data: { path: "x", text, port: null, cycle_ms: null, retain: null } });
  ask.mockResolvedValueOnce({ ok: false, error: "no file" });
  vi.mocked(plc.startModbus).mockImplementationOnce(async () => (calls.push("busy"), "the port is busy"));
  await autostart(wait);
  const again = `wait ${RETRY_MS}`;
  expect(calls).toEqual([again, "import", "run", "writes", "busy", again, "modbus"]);
});
