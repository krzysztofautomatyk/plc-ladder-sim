/** Answers without a backend, for the window opened in a browser. */
import { t } from "../i18n/index.svelte";
import type { CommandResult, ForceRecord, MemArea, PlcSymbol } from "../types";

/** The editor goes on without an answer to these. Everything else says that it is not there. */
const NOTHING_TO_SAY = new Set([
  "update_program",
  "check_program",
  "load_demo_program",
  "import_program_json",
  "start_simulation",
  "stop_simulation",
  "get_program",
  "set_cycle_ms",
  "set_discrete_input",
  "set_coil",
  "set_holding_register",
  "set_memory_bit",
  "set_memory_word",
  "reset_memory",
  "set_unsaved_changes",
  "discard_and_close",
  "set_zoom",
  "set_language",
  "leave_windows",
]);

const mockForces: ForceRecord[] = [];
let mockSymbols: PlcSymbol[] = [];
const sameForce = (a: ForceRecord, b: ForceRecord) =>
  a.area === b.area && a.index === b.index && (a.bit ?? null) === (b.bit ?? null);

export function mockInvoke<T>(cmd: string, _args?: Record<string, unknown>): CommandResult<T> {
  // No process image in the browser, and an error keeps hand-toggled values.
  // Not logged: the store asks twice a second.
  if (cmd === "get_memory_snapshot") {
    return { ok: false, error: "no process image in the browser" };
  }
  // The browser writes no log file. Not logged: the store asks every second.
  if (cmd === "get_audit_status") {
    return {
      ok: true,
      data: { path: null, problem: null, checked: false, break_line: null, unsaved: 0, outage: 0 } as T,
    };
  }
  // No server in the browser. Not logged: the store asks every second.
  if (cmd === "get_modbus_status") {
    return {
      ok: true,
      data: {
        enabled: false,
        running: false,
        port: 5020,
        bind: "127.0.0.1",
        write_enabled: false,
        last_error: "",
      } as T,
    };
  }
  // Nothing scans in the browser. Not logged: the chart asks many times a second.
  if (cmd === "set_trace_points") return { ok: true, data: 1 as T };
  if (cmd === "read_trace") {
    return { ok: true, data: { id: 1, next: 0, more: false, ms: [], starts: [], values: [] } as T };
  }
  // The simulated CPU runs in the backend. Not logged: the window asks for it when it opens.
  if (cmd === "s7_status") return { ok: false, error: "no simulated CPU in the browser" };
  // No server in the browser either.
  if (cmd.endsWith("_mcp_status")) return { ok: false, error: "no MCP server in the browser" };
  // Browser dev has no app data folder: keep the saved project in localStorage.
  if (cmd === "save_project_file") {
    const json = String(_args?.json ?? "");
    if (typeof localStorage !== "undefined") localStorage.setItem("plc-sim-project", json);
    return { ok: true, data: "localStorage" as T };
  }
  if (cmd === "load_project_file") {
    const json =
      typeof localStorage !== "undefined" ? localStorage.getItem("plc-sim-project") : null;
    return { ok: true, data: json as T };
  }
  if (cmd === "save_workspace_file") {
    const json = String(_args?.json ?? "");
    if (typeof localStorage !== "undefined") {
      try {
        localStorage.setItem("plc-sim-workspace", json);
      } catch (e) {
        return { ok: false, error: e instanceof Error ? e.message : String(e) };
      }
    }
    return { ok: true, data: "localStorage" as T };
  }
  if (cmd === "load_workspace_file") {
    const json =
      typeof localStorage !== "undefined" ? localStorage.getItem("plc-sim-workspace") : null;
    return { ok: true, data: json as T };
  }
  if (cmd === "save_block_drafts") {
    if (typeof localStorage !== "undefined") localStorage.setItem("plc-sim-drafts", String(_args?.json ?? ""));
    return { ok: true, data: null as T };
  }
  if (cmd === "load_block_drafts") {
    return { ok: true, data: (typeof localStorage !== "undefined" ? localStorage.getItem("plc-sim-drafts") : null) as T };
  }
  // TIA Portal is out of reach in the browser. Not logged: the store asks often.
  if (cmd === "tia_requests") return { ok: true, data: [] as T };
  if (cmd === "tia_set_project") return { ok: true, data: null as T };
  if (cmd.startsWith("tia_")) return { ok: false, error: t("TIA Portal działa tylko z aplikacją desktopową") };
  if (cmd === "get_start_notices") return { ok: true, data: { recovered: [], crash: null } as T };
  if (cmd === "get_autostart" || cmd === "restore_retained") return { ok: true, data: null as T };
  if (cmd === "log_window_error") return { ok: true, data: null as T };
  // The browser has nothing to update.
  if (cmd === "check_update") return { ok: false, error: "no updates in the browser" };
  console.warn(`[mock] ${cmd}`, _args);
  if (cmd === "get_status") {
    return {
      ok: true,
      data: {
        running: false,
        run_state: "stop",
        cycle_ms: 20,
        scan_count: 0,
        last_scan_us: 0,
        program_hash: "mock",
        program_version: "0.0.0",
        modbus_port: 5020,
        modbus_enabled: false,
        modbus_running: false,
        modbus_error: "",
        fault_code: 0,
        fault_message: "",
      } as T,
    };
  }
  if (cmd === "get_symbols") {
    return { ok: true, data: { symbols: mockSymbols } as T };
  }
  if (cmd === "set_symbols") {
    mockSymbols = (_args?.symbols ?? []) as PlcSymbol[];
    return { ok: true, data: { symbols: mockSymbols } as T };
  }
  if (cmd === "get_modbus_map") {
    return {
      ok: true,
      data: {
        entries: [],
        identity_fallback: true,
        write_protect_mode: "strict",
      } as T,
    };
  }
  if (cmd === "set_modbus_map") {
    return { ok: true, data: (_args?.map ?? { entries: [], identity_fallback: true, write_protect_mode: "strict" }) as T };
  }
  if (cmd === "get_logs") {
    return { ok: true, data: [] as T };
  }
  if (cmd === "clear_logs") {
    return { ok: true, data: 0 as T };
  }
  if (cmd === "get_forces") {
    return { ok: true, data: [...mockForces] as T };
  }
  if (cmd === "set_force_value") {
    const rec: ForceRecord = {
      area: _args?.area as MemArea,
      index: Number(_args?.index ?? 0),
      bit: _args?.bit == null ? undefined : Number(_args.bit),
      value: Number(_args?.value ?? 0),
    };
    const at = mockForces.findIndex((f) => sameForce(f, rec));
    if (at >= 0) mockForces[at] = rec;
    else mockForces.push(rec);
    return { ok: true, data: rec as T };
  }
  if (cmd === "release_force_value") {
    const target: ForceRecord = {
      area: _args?.area as MemArea,
      index: Number(_args?.index ?? 0),
      bit: _args?.bit == null ? undefined : Number(_args.bit),
      value: 0,
    };
    const at = mockForces.findIndex((f) => sameForce(f, target));
    if (at >= 0) mockForces.splice(at, 1);
    return { ok: true, data: (at >= 0) as T };
  }
  if (cmd === "release_all_forces") {
    const n = mockForces.length;
    mockForces.length = 0;
    return { ok: true, data: n as T };
  }
  if (cmd === "get_memory_config" || cmd === "set_memory_config") {
    const def = { inputs: 128, outputs: 128, markers: 1024, data16: 1024, data32: 0, internal16: 1024, timers: 64, counters: 64 };
    const lim = { inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256 };
    const config = (cmd === "set_memory_config" && _args?.config) || def;
    return { ok: true, data: { config, limits: lim, register_pool: 4096 } as T };
  }
  if (NOTHING_TO_SAY.has(cmd)) return { ok: true, data: null as T };
  return { ok: false, error: t("W przeglądarce tego nie ma. To działa tylko w aplikacji na komputerze.") };
}
