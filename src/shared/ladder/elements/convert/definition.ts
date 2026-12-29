import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const convertDefinition: ElementDefinition<"convert"> = {
  kind: "convert",
  category: "math",
  label: "CONV",
  shortLabel: "CONV",
  get help() { return t("Writes the number at IN to OUT in another type."); },
  cellClass: "fb",
  create: () => ({
    type: "convert",
    id: newId("conv"),
    from: "int",
    to: "real",
    source: { area: "holding", index: 0 },
    dest: { area: "holding", index: 2 },
  }),
  topLabel: () => "CONV",
  bottomLabel: (el, fmt) => `${fmt(el.source)} → ${fmt(el.dest)}`,
};
