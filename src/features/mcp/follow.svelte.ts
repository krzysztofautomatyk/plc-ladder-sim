/** What an AI client changes in the imported project and its simulation, shown in the window. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import type { McpStatus } from "../../shared/types";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { s7 } from "../sim7/s7.svelte";

class ClientImport {
  private busy = false;
  /** The import with the changes of the client, and the open one that it is for. */
  private waiting = $state.raw<{ of: string; to: string } | null>(null);
  /** Id of the import that waits for the decision of the user. */
  readonly offered = $derived(this.waiting && this.waiting.of === mirror.id ? this.waiting.to : null);

  /**
   * Offers the import that a client has made of the open one, and shows a program that it has
   * put into the simulated CPU. The backend has loaded that already, so nothing starts again.
   */
  async follow(status: Pick<McpStatus, "import" | "simulated"> | null): Promise<void> {
    if (this.busy || !status) return;
    const open = mirror.id;
    if (!open || !mirror.index) return void (this.waiting = null);
    const to = status.import?.from.includes(open) ? status.import.to : null;
    this.waiting = to ? { of: open, to } : null;
    if (to || s7.on || status.simulated !== open) return;
    await this.alone(() => s7.meet());
  }

  /** A draft in the block editor stays as it is. */
  async decide(yes: boolean): Promise<void> {
    const to = this.offered;
    if (!to || this.busy) return;
    await this.alone(() => (yes ? this.take(to) : this.decline(to)));
  }

  private async alone(work: () => Promise<void>) {
    this.busy = true;
    try {
      await work();
    } finally {
      this.busy = false;
    }
  }

  private async take(to: string) {
    const open = mirror.id;
    const res = await api.tiaMirrorIndex(to);
    if (!res.ok || !res.data) return void (plc.problem = res.error ?? t("Nieznany błąd"));
    const known = await api.tiaDecideImport(to, true);
    this.waiting = null;
    // The client has gone on, or the user has opened something else, in the meantime.
    if (!known.data || mirror.id !== open) return;
    mirror.replace(to, res.data);
    mirror.forget();
    const shown = mirror.current;
    if (shown !== null) void mirror.load(shown);
    plc.message = t("Klient MCP (AI) zmienił wartości startowe w projekcie.");
    await s7.meet();
  }

  private async decline(to: string) {
    const known = await api.tiaDecideImport(to, false);
    this.waiting = null;
    if (!known.data) return;
    // The simulated CPU may have the values of the client.
    await s7.meet();
    if (s7.status?.mirror === to) await s7.reload(s7.status.state === "run");
  }
}

export const clientImport = new ClientImport();
