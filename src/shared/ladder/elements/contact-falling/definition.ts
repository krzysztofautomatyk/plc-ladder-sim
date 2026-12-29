import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const contactFallingDefinition: ElementDefinition<"contact_falling"> = {
  kind: "contact_falling",
  category: "bit_logic",
  get label() { return t("Falling edge ↓"); },
  shortLabel: "N",
  get help() { return t("Negative transition (N). TRUE for one scan on 1→0."); },
  cellClass: "edge",
  create: () => ({
    type: "contact_falling",
    id: newId("n"),
    address: { area: "discrete", index: 0 },
  }),
  topLabel: (el, fmt) => fmt(el.address),
  bottomLabel: () => "N  ↓  1→0",
};
