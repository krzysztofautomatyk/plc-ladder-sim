import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const edgeDefinition: ElementDefinition<"edge"> = {
  kind: "edge",
  category: "bit_logic",
  label: "P_TRIG / N_TRIG",
  shortLabel: "P_TRIG",
  get help() { return t("One scan of power when the power before it comes (P_TRIG) or goes (N_TRIG)."); },
  cellClass: "fb",
  create: () => ({ type: "edge", id: newId("trig"), op: "p" }),
  topLabel: (el) => `${el.op.toUpperCase()}_TRIG`,
  bottomLabel: () => "",
};
