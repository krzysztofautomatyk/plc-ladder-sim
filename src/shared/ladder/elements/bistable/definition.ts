import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const bistableDefinition: ElementDefinition<"bistable"> = {
  kind: "bistable",
  category: "bit_logic",
  label: "SR / RS",
  shortLabel: "SR",
  get help() { return t("Flip-flop: SR resets first, RS sets first."); },
  cellClass: "fb",
  create: () => ({
    type: "bistable",
    id: newId("sr"),
    op: "sr",
    address: { area: "memory_bit", index: 0 },
    other_address: { area: "discrete", index: 1 },
  }),
  topLabel: (el, fmt) => `${el.op.toUpperCase()} ${fmt(el.address)}`,
  bottomLabel: (el, fmt) => fmt(el.other_address),
};
