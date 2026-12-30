/** What a screen reader says about a network, and where its lines can go without a mouse. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { known } from "../model/instructions";
import type { Scope } from "../model/operands";
import type { Layout } from "./graphLayout";
import { nameOf } from "./ladEdit";
import { aims, pinSpots, type Aim } from "./spots";

/** `Styk zwierny "Start"`, `TON "T1", PT T#5s`. */
function describe(part: MirrorPart): string {
  const not = part.negated?.length ? t("zanegowane: {0}", part.negated.filter((n) => n !== "operand").join(", ") || nameOf(part)) : "";
  const { operand, ...reads } = part.reads ?? {};
  const more = [
    ...Object.entries(reads).map(([pin, text]) => `${pin} ${text}`),
    ...Object.entries(part.writes ?? {}).map(([pin, texts]) => `${pin} ${texts.join(", ")}`),
  ];
  const head = [known(part)?.title ?? nameOf(part), operand, part.instance].filter(Boolean).join(" ");
  return [head, not, ...more].filter(Boolean).join(", ");
}

/** The chosen element with its place in the network; empty when nothing is chosen. */
export function about(graph: MirrorGraph, ids: ReadonlySet<number>): string {
  if (!ids.size) return "";
  if (ids.size > 1) return t("Zaznaczono elementów: {0}", ids.size);
  const at = graph.parts.findIndex((p) => ids.has(p.id));
  return at < 0 ? "" : t("{0}, {1} z {2}", describe(graph.parts[at]!), at + 1, graph.parts.length);
}

/** Every end that a line from this element can have. `pin` is the output it leaves from. */
export function joinTargets(graph: MirrorGraph, ladder: boolean, plan: Layout, sheet: string, from: number, scope: Scope): { label: string; pin: string; aim: Aim }[] {
  const outs = ladder ? [""] : pinSpots(graph, plan).flatMap((p) => (p.out && p.spot.id === from && "pin" in p.spot ? [p.spot.pin] : []));
  const seen = new Set<string>();
  return outs.flatMap((pin) =>
    aims(graph, ladder, plan, { kind: "wire", sheet, from, pin }, sheet, scope).flatMap((aim) => {
      const to = graph.parts.find((p) => p.id === (aim.to ?? aim.spot.id));
      if (!to) return [];
      const into = "pin" in aim.spot && !aim.to ? aim.spot.pin : "";
      const label = [outs.length > 1 ? `${pin} →` : "", describe(to), into && t("wejście {0}", into)].filter(Boolean).join(" ");
      if (seen.has(`${pin}|${aim.to ?? aim.spot.id}|${into}`)) return [];
      seen.add(`${pin}|${aim.to ?? aim.spot.id}|${into}`);
      return [{ label, pin, aim }];
    }),
  );
}
