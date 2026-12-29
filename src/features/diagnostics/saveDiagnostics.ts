/** One ZIP file for whoever helps the user. It stays on this computer: the user sends it, or does not. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { plc } from "../../shared/stores/plc.svelte";

export async function saveDiagnostics() {
  const res = await api.saveDiagnostics();
  if (!res.ok) plc.problem = t("Nie zapisano diagnostyki: {0}", res.error);
  else if (res.data) plc.message = t("Zapisano diagnostykę: {0}", res.data);
}
