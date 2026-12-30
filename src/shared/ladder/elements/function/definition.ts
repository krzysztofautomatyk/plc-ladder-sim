import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";
import { newBoxType } from "../../numberTypes";

export const functionDefinition: ElementDefinition<"function"> = {
  kind: "function",
  category: "math",
  label: "LIMIT…SCALE_X",
  shortLabel: "LIMIT",
  get help() { return t("Limits a value, chooses an input or scales a range."); },
  cellClass: "fb",
  create: () => ({
    type: "function",
    id: newId("fn"),
    ...newBoxType(),
    op: "limit",
    a: { area: "constant", index: 0 },
    b: { area: "holding", index: 0 },
    c: { area: "constant", index: 100 },
    dest: { area: "holding", index: 1 },
  }),
  topLabel: (el) => el.op.toUpperCase(),
  bottomLabel: (el, fmt) => `${fmt(el.b)} → ${fmt(el.dest)}`,
};
