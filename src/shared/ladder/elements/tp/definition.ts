import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const tpDefinition: ElementDefinition<"tp"> = {
  kind: "tp",
  category: "timer",
  label: "TP",
  shortLabel: "TP",
  get help() { return t("Pulse. A rising edge of IN gives Q for PT."); },
  cellClass: "fb",
  create: () => ({
    type: "tp",
    id: newId("tp"),
    preset_ms: 1000,
    timer_index: 10,
    done_address: null,
  }),
  topLabel: (el) => `T${el.timer_index}`,
  bottomLabel: (el) => `PT ${el.preset_ms} ms`,
};
