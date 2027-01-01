/** The recording of single scans: its settings belong to the project, the recording to the simulated CPU. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { keepMeta, readMeta } from "../../shared/stores/mainMeta";
import { plc } from "../../shared/stores/plc.svelte";
import { savedFile } from "../../shared/stores/savedFile.svelte";
import type { S7Recording } from "../../shared/types/s7";
import { csvOf, orderOf, readPlan, RECORD, type Plan } from "./recording";
import { s7 } from "./s7.svelte";

class Recorder {
  readonly plan = $derived(readPlan(readMeta(RECORD)));
  now = $state.raw<S7Recording | null>(null);
  readonly busy = $derived(this.now?.phase === "waiting" || this.now?.phase === "recording");

  change = (more: Partial<Plan>) => keepMeta(RECORD, JSON.stringify({ ...this.plan, ...more }));

  async start() {
    const res = await api.s7Record(orderOf(this.plan));
    if (!res.ok) return s7.refuse(res.error);
    this.now = res.data ?? null;
  }
  /** What was taken so far stays. */
  async stop() {
    const res = await api.s7Record(null);
    if (res.ok) this.now = res.data ?? null;
    else s7.refuse(res.error);
  }
  async ask() {
    const res = await api.s7Recording();
    this.now = res.ok ? (res.data ?? null) : null;
  }

  /** Asks how far it is, until the returned function is called. */
  watch(): () => void {
    let on = true;
    const again = async () => {
      if (!on) return;
      await this.ask();
      if (on && this.busy) setTimeout(again, 400);
    };
    void again();
    return () => (on = false);
  }

  async save() {
    if (!this.now) return;
    const name = `${plc.projectName} ${t("nagranie")}.csv`;
    const res = await api.saveTextFile(name, csvOf(this.now));
    if (res.ok && res.data) savedFile.show(res.data, t("Nagranie zapisane"));
    else savedFile.fail(name, res.error ?? "");
  }
}
export const recorder = new Recorder();
