import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";

export const wireDefinition: ElementDefinition<"wire"> = {
  kind: "wire",
  category: "wire",
  get label() { return t("Open branch"); },
  shortLabel: "──",
  get help() { return t("Horizontal continuity wire / open branch placeholder."); },
  cellClass: "wire",
  create: () => ({
    type: "wire",
    id: newId("w"),
  }),
  topLabel: () => "",
  bottomLabel: () => "",
};
