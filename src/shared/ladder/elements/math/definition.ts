import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";
import { newBoxType } from "../../numberTypes";

export const mathDefinition: ElementDefinition<"math"> = {
  kind: "math",
  category: "math",
  get label() { return t("ADD…DIV"); },
  shortLabel: "±",
  get help() { return t("Math block: ADD / SUB / MUL / DIV on word addresses."); },
  cellClass: "fb",
  create: () => ({
    type: "math",
    id: newId("math"),
    ...newBoxType(),
    op: "add",
    a: { area: "holding", index: 0 },
    b: { area: "holding", index: 1 },
    dest: { area: "holding", index: 2 },
  }),
  topLabel: (el) => el.op.toUpperCase(),
  bottomLabel: (el, fmt) => `${fmt(el.a)} → ${fmt(el.dest)}`,
};
