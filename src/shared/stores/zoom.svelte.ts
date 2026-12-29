/** How large the whole window is drawn, kept on this computer. The web view does it, so nothing has to be measured anew. */
import { t } from "../i18n/index.svelte";
import { api } from "../ipc/api";
import { messages } from "./messages.svelte";

const STORE = "plc-sim-zoom";
export const STEPS = [80, 90, 100, 110, 125, 150, 175, 200] as const;

function read(): number {
  try {
    const known = Number(localStorage.getItem(STORE));
    return STEPS.find((step) => step === known) ?? 100;
  } catch {
    return 100;
  }
}

class Zoom {
  percent = $state(read());

  /** At the start; the usual size needs no request. */
  restore() {
    if (this.percent !== 100) void this.apply(this.percent, true);
  }

  /** One step larger or smaller; nothing at the end of the scale. */
  step(way: 1 | -1) {
    const next = STEPS[STEPS.findIndex((step) => step === this.percent) + way];
    if (next) void this.apply(next);
  }

  async apply(percent: number, quiet = false) {
    const res = await api.setZoom(percent);
    if (!res.ok) {
      if (!quiet) messages.tell(t("Nie zmieniono powiększenia: {0}", res.error), true);
      return;
    }
    this.percent = percent;
    if (!quiet) messages.tell(t("Powiększenie okna: {0} %", percent), false);
    try {
      localStorage.setItem(STORE, String(percent));
    } catch {
      // Without room for it the choice holds until the end.
    }
  }
}

export const zoom = new Zoom();
