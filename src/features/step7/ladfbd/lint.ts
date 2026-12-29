/**
 * What TIA Portal does not take in a network of LAD or FBD, after "Rules for the use of LAD elements"
 * and "Rules for the use of FBD elements" in the help of STEP 7 V21.
 */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { COMPARES, isContact, isGate } from "../model/instructions";
import { nameOf, unfinished } from "./ladEdit";

export interface Fault {
  id: number;
  text: string;
}

const CONSTANT = /^(bool#)?(true|false|0|1)$/i;
const jumps = (p: MirrorPart) => !p.call && ["Jump", "JumpNot"].includes(p.name);

export function lintGraph(graph: MirrorGraph, ladder: boolean): Fault[] {
  const out: Fault[] = [];
  /** Whether logic, and not only the rail or nothing, feeds this input. */
  const fed = (p: MirrorPart, pin: string) => !!p.reads?.[pin] || graph.wires.some(([from, , to, into]) => to === p.id && into === pin && from !== 0);
  for (const p of graph.parts) {
    if (p.call) continue;
    const bits = isContact(p) ? ["operand"] : isGate(p) ? Object.keys(p.reads ?? {}) : [];
    if (bits.some((pin) => CONSTANT.test(p.reads?.[pin]?.trim() ?? ""))) out.push({ id: p.id, text: t("{0}: stałej nie można tu wpisać, potrzebna jest zmienna Bool.", nameOf(p)) });
    if (["PBox", "NBox"].includes(p.name) && !fed(p, "in")) out.push({ id: p.id, text: t("{0} potrzebuje przed sobą logiki, nie może stać na początku.", nameOf(p)) });
    if (p.name === "JumpNot" && !fed(p, "in")) out.push({ id: p.id, text: t("{0} potrzebuje przed sobą logiki, nie może stać na początku.", nameOf(p)) });
  }
  const over = graph.parts.filter(jumps)[1];
  if (over) out.push({ id: over.id, text: t("W networku może być tylko jeden skok.") });
  if ((graph.labels?.length ?? 0) > 1) out.push({ id: 0, text: t("W networku może być tylko jedna etykieta.") });
  const ends = ladder
    ? unfinished(graph)
    : graph.parts.filter((p) => !p.call && (isGate(p) || COMPARES.includes(p.name) || ["PBox", "NBox"].includes(p.name)) && !p.writes?.out?.length && !graph.wires.some(([from]) => from === p.id)).map((p) => p.id);
  for (const id of ends) out.push({ id, text: ladder ? t("Szczebel musi kończyć się cewką albo blokiem.") : t("Wynik tej logiki nigdzie nie idzie. Dodaj przypisanie albo blok.") });
  return out;
}
