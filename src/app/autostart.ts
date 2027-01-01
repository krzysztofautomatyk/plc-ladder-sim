/**
 * A start without a user: the project of `PLC_SIM_AUTOSTART` goes to RUN and Modbus clients may read and write it.
 * Without the variable nothing happens. A step that fails, such as a busy port, is tried again until it works.
 */
import { t } from "../shared/i18n/index.svelte";
import { api } from "../shared/ipc/api";
import { plc } from "../shared/stores/plc.svelte";

export const RETRY_MS = 5000;
const pause = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

export async function autostart(wait: (ms: number) => Promise<void> = pause) {
  const ask = async () => {
    const res = await api.getAutostart();
    if (!res.ok) plc.problem = t("Autostart: {0}. Następna próba za {1} s.", res.error ?? "", RETRY_MS / 1000);
    return res;
  };
  let asked = await ask();
  while (!asked.ok) {
    await wait(RETRY_MS);
    asked = await ask();
  }
  const wanted = asked.data;
  if (!wanted) return;

  const { port, cycle_ms: cycle, retain } = wanted;
  /** Each gives whether it worked; the store says what went wrong. */
  const steps = [
    () => plc.importProjectJson(wanted.text, true),
    async () => {
      if (cycle !== null) await plc.setCycle(cycle);
      return cycle === null || plc.cycleMs === cycle;
    },
    async () => {
      // It never holds the start up: without it the run begins with the values of the project.
      const kept = retain === null ? null : await api.restoreRetained();
      const reason = kept?.ok ? (kept.data?.restored === false ? kept.data.detail : "") : (kept?.error ?? "");
      if (reason) plc.problem = t("Pamięć podtrzymywana: start od wartości z projektu ({0})", reason);
      return true;
    },
    async () => {
      await plc.start();
      return plc.status?.run_state === "run";
    },
    async () => {
      if (port !== null && plc.modbus.port !== port) await plc.setModbusPort(port);
      return port === null || plc.modbus.port === port;
    },
    async () => (await plc.setModbusWriteEnabled(true)) === null,
    async () => (await plc.startModbus()) === null,
  ];
  for (const step of steps) while (!(await step())) await wait(RETRY_MS);
  plc.message = t("Autostart: {0} pracuje, Modbus na porcie {1}, zapis włączony", plc.projectName, plc.modbus.port);
}
