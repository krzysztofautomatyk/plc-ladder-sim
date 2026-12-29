import { t } from "../../../i18n/index.svelte";
import type { ElementDefinition } from "../_shared/types";
import { newId } from "../_shared/id";
import { newBoxType } from "../../numberTypes";

const CMP_LABEL: Record<string, string> = {
  eq: "==",
  ne: "<>",
  gt: ">",
  ge: ">=",
  lt: "<",
  le: "<=",
};

export const compareDefinition: ElementDefinition<"compare"> = {
  kind: "compare",
  category: "math",
  get label() { return t("Compare"); },
  shortLabel: "<>",
  get help() { return t("Compare A and B; power continues when relation holds."); },
  cellClass: "fb",
  create: () => ({
    type: "compare",
    id: newId("cmp"),
    ...newBoxType(),
    op: "ge",
    a: { area: "holding", index: 0 },
    b: { area: "holding", index: 1 },
  }),
  topLabel: (el) => `CMP ${CMP_LABEL[el.op] ?? el.op}`,
  bottomLabel: (el, fmt) => `${fmt(el.a)}  ${fmt(el.b)}`,
};
