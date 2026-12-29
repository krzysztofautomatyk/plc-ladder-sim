/** What an AI client changes in the imported project and its simulation, shown in the window. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import type { McpStatus } from "../../shared/types";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { s7 } from "../sim7/s7.svelte";

let busy = false;

/**
 * Takes up the import that has replaced the open one, and a program that the client has put
 * into the simulated CPU. The backend has loaded it already, so nothing starts again here.
 * A draft in the block editor stays as it is.
 */
export async function followClient(status: Pick<McpStatus, "import" | "simulated"> | null): Promise<void> {
  if (busy || !status || !mirror.id || !mirror.index) return;
  const open = mirror.id;
  const next = status.import?.from.includes(open) ? status.import.to : null;
  if (!next && (s7.on || status.simulated !== open)) return;
  busy = true;
  try {
    if (next) {
      const res = await api.tiaMirrorIndex(next);
      // The user may have opened something else, or changed it, in the meantime.
      if (!res.ok || !res.data || mirror.id !== open) return;
      mirror.replace(next, res.data);
      mirror.forget();
      const shown = mirror.current;
      if (shown !== null) void mirror.load(shown);
      plc.message = t("Klient MCP (AI) zmienił wartości startowe w projekcie.");
    }
    await s7.meet();
  } finally {
    busy = false;
  }
}
