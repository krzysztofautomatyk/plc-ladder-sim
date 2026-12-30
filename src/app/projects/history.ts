/** The projects of the application in the order in which they were opened. */
import { localeTag, t } from "../../shared/i18n/index.svelte";
import { plc } from "../../shared/stores/plc.svelte";

export interface PastProject {
  id: string;
  name: string;
  kind: "S7" | "LAD";
  /** When it was opened last, else when it was saved. */
  at: string;
  /** It was opened since the history is kept. */
  opened: boolean;
}

export function projectHistory(): PastProject[] {
  return plc.projects
    .filter((p) => p.id)
    .map((p): PastProject => {
      const opened = plc.openedAt[p.id!];
      return { id: p.id!, name: p.name, kind: p.controller === "siemens" ? "S7" : "LAD", at: opened ?? p.savedAt, opened: !!opened };
    })
    .sort((a, b) => Number(b.opened) - Number(a.opened) || b.at.localeCompare(a.at));
}

/** `dzisiaj 21:15`, `wczoraj 9:03`, else the date. */
export function when(at: string, now = new Date()): string {
  const date = new Date(at);
  if (!at || Number.isNaN(date.getTime())) return "";
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((midnight(now) - midnight(date)) / 86_400_000);
  const time = date.toLocaleTimeString(localeTag(), { hour: "2-digit", minute: "2-digit" });
  if (days === 0) return t("dzisiaj {0}", time);
  if (days === 1) return t("wczoraj {0}", time);
  return date.toLocaleDateString(localeTag());
}
