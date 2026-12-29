/** What a line of the comparison is called, for the list and for a screen reader. */
import { t } from "../../../shared/i18n/index.svelte";
import { kindName } from "../words";
import type { Row } from "./projects";

export function rowName({ kind, before, after }: Row): string {
  const name = t("Sieć {0}", (after ?? before)!.number);
  if (kind === "same") return name;
  return `${name}: ${kind === "moved" ? t("przeniesiono") : kindName(kind)}`;
}
