/**
 * The MCP server as the window knows it. The token of a new client lives only
 * here, until the user closes its panel or the app.
 */
import { t } from "../i18n/index.svelte";
import { api } from "../ipc/api";
import type {
  CommandResult,
  McpCheck,
  McpDecision,
  McpProposal,
  McpRole,
  McpStatus,
} from "../types";

const REFRESH_MS = 2000;

const isWaiting = (p: McpProposal) => p.state === "pending" || p.state === "applying";

class McpStore {
  status = $state<McpStatus | null>(null);
  /** What the last action failed with. */
  error = $state("");
  busy = $state(false);
  created = $state<{ id: string; token: string } | null>(null);
  checks = $state<McpCheck[] | null>(null);
  /** Newest first. Not deep: a program is large and never changed here. */
  proposals = $state.raw<McpProposal[]>([]);
  /** The proposal on the screen. */
  reviewing = $state.raw<McpProposal | null>(null);
  private loadedRevision = 0;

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
    if (res.data.revision !== this.loadedRevision) await this.loadProposals(res.data.revision);
  }

  /** Proposals that no user has decided about. */
  get waiting(): McpProposal[] {
    return this.proposals.filter(isWaiting);
  }

  /** The reviewed proposal was replaced by its client, so it cannot be applied. */
  get outdated(): boolean {
    const id = this.reviewing?.id;
    return id !== undefined && !this.waiting.some((p) => p.id === id);
  }

  private async loadProposals(revision: number) {
    const res = await api.getMcpProposals();
    if (!res.ok || !res.data) return;
    this.loadedRevision = revision;
    this.take(res.data);
  }

  /**
   * What the user is reading stays on the screen when a newer proposal comes: a
   * click must never meet something that was not there a moment ago.
   */
  private take(list: McpProposal[]) {
    this.proposals = list;
    if (!this.reviewing) this.showNext();
  }

  showNext() {
    this.reviewing = this.waiting[0] ?? null;
  }

  /** One step with a proposal; `true` when the backend took it. */
  async decide(id: string, step: McpDecision, note = ""): Promise<boolean> {
    const list = await this.run(() => api.decideMcpProposal(id, step, note));
    if (!list) return false;
    if (step === "applied" || step === "reject") this.reviewing = null;
    this.take(list);
    return true;
  }

  /**
   * Holds the proposal, loads it with `load` and records the end. Gives what went
   * wrong, or `null` when the user or a newer proposal stopped it.
   */
  async apply(
    proposal: McpProposal,
    note: string,
    load: () => Promise<string[] | null>,
  ): Promise<string[] | null> {
    // Left over from a window that was closed or reloaded while it was loading.
    const held = this.proposals.find((p) => p.id === proposal.id)?.state === "applying";
    if (!held && !(await this.decide(proposal.id, "claim"))) return null;
    let errors: string[] | null;
    try {
      errors = await load();
    } catch (e) {
      errors = [e instanceof Error ? e.message : String(e)];
    }
    if (errors === null || errors.length > 0) {
      const kept = this.error;
      await this.decide(proposal.id, "release");
      this.error = kept;
      return errors;
    }
    await this.decide(proposal.id, "applied", note);
    return [];
  }

  private async run<T>(action: () => Promise<CommandResult<T>>) {
    if (this.busy) return null;
    this.busy = true;
    this.error = "";
    try {
      const res = await action();
      if (res.ok && res.data) return res.data;
      this.error = res.error ?? t("Nieznany błąd");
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
