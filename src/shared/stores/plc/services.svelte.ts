/** Symbols, the Modbus server, logs and the size of the memory. */
import { t } from "../../i18n/index.svelte";
import { setMembers } from "../../ladder/address/addressFormat";
import { api } from "../../ipc/api";
import type {
  AppView,
  MemoryConfig,
  ModbusMapSnapshot,
  ModbusStatus,
  PlcSymbol,
} from "../../types";
import { MODBUS_REFRESH_MS } from "./helpers";
import { Values } from "./values.svelte";

export class Services extends Values {
  /**
   * Asks about the Modbus server every second: it makes no event when it cannot
   * accept connections. Like `watchAudit()`, not part of `init()`.
   */
  watchModbus() {
    let asking = false;
    const timer = setInterval(async () => {
      if (asking) return;
      asking = true;
      try {
        await this.askModbusStatus();
      } finally {
        asking = false;
      }
    }, MODBUS_REFRESH_MS);
    this.unsubs.push(() => clearInterval(timer));
  }

  /** Silent, except that a problem of the server and its end get a message. */
  protected async askModbusStatus() {
    const before = this.modbus;
    const res = await api.getModbusStatus();
    // A command that finished meanwhile knows better than this answer.
    if (!res.ok || !res.data || this.modbus !== before) return;
    const problem = res.data.last_error;
    if (problem && problem !== before.last_error) {
      this.problem = t("Modbus: {0}", problem);
    } else if (!problem && this.message === t("Modbus: {0}", before.last_error)) {
      this.message = t("Modbus: accepting connections again");
    }
    this.modbus = res.data;
  }

  setView(v: AppView) {
    this.view = v;
  }

  protected takeSymbols(symbols: PlcSymbol[]) {
    setMembers(symbols);
    this.symbols = symbols;
  }

  async refreshSymbols() {
    const res = await api.getSymbols();
    if (res.ok && res.data) this.takeSymbols(res.data.symbols);
  }

  async saveSymbols(symbols: PlcSymbol[]): Promise<string | null> {
    const res = await api.setSymbols(symbols);
    if (res.ok && res.data) {
      this.takeSymbols(res.data.symbols);
      this.message = t("PLC tags saved ({0})", this.symbols.length);
      return null;
    }
    this.problem = res.error ?? t("save symbols failed");
    return res.error ?? t("save symbols failed");
  }

  async refreshModbus() {
    const [st, map] = await Promise.all([api.getModbusStatus(), api.getModbusMap()]);
    if (st.ok && st.data) this.modbus = st.data;
    if (map.ok && map.data) this.modbusMap = map.data;
  }

  async refreshLogs(limit = 500, level = "trace") {
    const res = await api.getLogs(limit, level);
    if (res.ok && res.data) this.logs = res.data;
  }

  async clearLogs() {
    const res = await api.clearLogs();
    if (res.ok) this.logs = [];
  }

  async refreshMemoryConfig() {
    const res = await api.getMemoryConfig();
    if (res.ok && res.data) {
      this.memoryConfig = res.data.config;
      this.memoryLimits = res.data.limits;
      this.registerPool = res.data.register_pool;
    }
  }

  async saveMemoryConfig(config: MemoryConfig): Promise<string | null> {
    const res = await api.setMemoryConfig(config);
    if (res.ok && res.data) {
      this.memoryConfig = res.data.config;
      this.memoryLimits = res.data.limits;
      this.registerPool = res.data.register_pool;
      this.message = t("Memory allocation saved");
      return null;
    }
    this.problem = res.error ?? t("save memory allocation failed");
    return res.error ?? t("save failed");
  }

  async startModbus(): Promise<string | null> {
    const res = await api.startModbus();
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = t("Modbus ON · port {0}", res.data.port);
      return null;
    }
    const error = res.error ?? t("Modbus start failed");
    this.problem = error;
    await this.refreshModbus();
    return error;
  }

  async stopModbus() {
    const res = await api.stopModbus();
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = t("Modbus OFF");
    }
  }

  async setModbusPort(port: number) {
    const res = await api.setModbusPort(port);
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = t("Modbus port → {0}", port);
    } else {
      this.problem = res.error ?? t("set port failed");
      await this.refreshModbus();
    }
  }

  async setModbusWriteEnabled(allow: boolean): Promise<string | null> {
    const res = await api.setModbusWriteEnabled(allow);
    if (res.ok && res.data) {
      this.modbus = res.data;
      this.message = allow ? t("Modbus writes enabled") : t("Modbus read-only");
      return null;
    }
    const error = res.error ?? t("set Modbus write mode failed");
    this.problem = error;
    await this.refreshModbus();
    return error;
  }

  async saveModbusMap(map: ModbusMapSnapshot): Promise<string | null> {
    const res = await api.setModbusMap(map);
    if (res.ok && res.data) {
      this.modbusMap = res.data;
      this.message = t("Modbus map saved ({0} entries)", res.data.entries.length);
      return null;
    }
    this.problem = res.error ?? t("save map failed");
    return res.error ?? t("save map failed");
  }

  /** Server and write gate as read from the backend, for status messages. */
  protected modbusStateText(st: ModbusStatus): string {
    return `MB ${st.running ? "ON" : "OFF"} :${st.port} · writes ${st.write_enabled ? "ON" : "OFF"}`;
  }
}
