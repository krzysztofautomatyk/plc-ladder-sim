/**
 * The MCP server as the window knows it. The token of a new client lives only
 * here, until the user closes its panel or the app.
 */
import { api } from "../lib/api";
import type { CommandResult, McpCheck, McpRole, McpStatus } from "../lib/types";

const REFRESH_MS = 2000;

class McpStore {
  status = $state<McpStatus | null>(null);
  /** What the last action failed with. */
  error = $state("");
  busy = $state(false);
  created = $state<{ id: string; token: string } | null>(null);
  checks = $state<McpCheck[] | null>(null);

  /** Asks while the window is open; a server started by a file shows up too. */
  watch(): () => void {
    void this.refresh();
    const timer = setInterval(() => void this.refresh(), REFRESH_MS);
    return () => clearInterval(timer);
  }

  async refresh() {
    if (this.busy) return;
    const before = this.status;
    const res = await api.getMcpStatus();
    // An answer older than the result of a click is dropped.
    if (!res.ok || !res.data || this.busy || this.status !== before) return;
    this.status = res.data;
  }

  private async run<T>(action: () => Promise<CommandResult<T>>) {
    if (this.busy) return null;
    this.busy = true;
    this.error = "";
    try {
      const res = await action();
      if (res.ok && res.data) return res.data;
      this.error = res.error ?? "Nieznany błąd";
      return null;
    } finally {
      this.busy = false;
    }
  }

  private async change(action: () => Promise<CommandResult<McpStatus>>) {
    const status = await this.run(action);
    // The results of the test are of the server before the change.
    this.checks = null;
    if (status) this.status = status;
    else await this.refresh();
    return status !== null;
  }

  start = () => this.change(() => api.startMcp());
  stop = () => this.change(() => api.stopMcp());
  setPort = (port: number) => this.change(() => api.setMcpPort(port));

  async add(id: string, role: McpRole, tags: string[], days: number): Promise<boolean> {
    const added = await this.run(() => api.addMcpClient(id, role, tags, days));
    if (!added) return false;
    this.checks = null;
    this.status = added.status;
    this.created = { id, token: added.token };
    return true;
  }

  async remove(id: string) {
    const removed = await this.change(() => api.removeMcpClient(id));
    if (removed && this.created?.id === id) this.created = null;
  }

  async test() {
    const checks = await this.run(() => api.testMcp(this.created?.token ?? null));
    if (checks) this.checks = checks;
  }
}

export const mcp = new McpStore();
