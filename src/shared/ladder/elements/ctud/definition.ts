import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const ctudDefinition: ElementDefinition<"ctud"> = {
  kind: "ctud",
  category: "counter",
  label: "CTUD",
  shortLabel: "CTUD",
  get help() { return t("Count up with the power and down with CD."); },
  cellClass: "fb",
  create: () => ({
    type: "ctud",
    id: newId("ctud"),
    preset: 10,
    counter_index: 10,
    down_address: null,
    reset_address: null,
    load_address: null,
    done_address: null,
    zero_address: null,
  }),
  topLabel: (el) => `C${el.counter_index}`,
  bottomLabel: (el) => `PV ${el.preset}`,
};
