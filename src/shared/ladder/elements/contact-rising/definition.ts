import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const contactRisingDefinition: ElementDefinition<"contact_rising"> = {
  kind: "contact_rising",
  category: "bit_logic",
  get label() { return t("Rising edge ↑"); },
  shortLabel: "P",
  get help() { return t("Positive transition (P). TRUE for one scan on 0→1."); },
  cellClass: "edge",
  create: () => ({
    type: "contact_rising",
    id: newId("p"),
    address: { area: "discrete", index: 0 },
  }),
  topLabel: (el, fmt) => fmt(el.address),
  bottomLabel: () => "P  ↑  0→1",
};
