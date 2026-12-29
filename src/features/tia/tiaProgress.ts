/** How far the reading of a whole project is, from what the worker tells. */
import { t } from "../../shared/i18n/index.svelte";

export interface TiaProgress {
  kind: string;
  name: string;
  at: number;
  of: number;
  /** When this part began, and at which number. */
  since: number;
  first: number;
  /** Milliseconds to the end of this part; null while nobody can know it. */
  left: number | null;
}

/** The new state, or null when the stage has no number. */
export function progressOf(before: TiaProgress | null, stage: string, now: number): TiaProgress | null {
  const m = stage.match(/^progress (\d+)\/(\d+) (\w+) (.*)$/);
  if (!m) return null;
  const [at, of, kind, name] = [Number(m[1]), Number(m[2]), m[3]!, m[4]!];
  const same = before?.kind === kind && before.of === of;
  const since = same ? before.since : now;
  const first = same ? before.first : at;
  const done = at - first;
  const left = done >= 5 && now - since > 3000 ? ((now - since) / done) * (of - at + 1) : null;
  return { kind, name, at, of, since, first, left };
}

export function leftText(left: number): string {
  const minutes = Math.round(left / 60_000);
  return minutes < 1 ? t("mniej niż minuta") : t("około {0} min", minutes);
}
