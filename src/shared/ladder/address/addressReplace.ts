/**
 * Replacing an address in a part of the project: first a plan that can be shown,
 * then the changed networks. T and C stand for the whole timer or counter, so
 * T0 → T5 gives the block another number and moves everything that reads it.
 */
import { t } from "../../i18n/index.svelte";
import type {
  Address,
  LadderElement,
  MemoryConfig,
  PlcProgramUnit,
  PlcSymbol,
  Rung,
} from "../../types";
import { formatAddress } from "./addressFormat";
import { mapElement, mapRungs, type AddressMap } from "./addressMap";
import { bankOf } from "./banks";
import { collectProgramUsage, elementUses, type AddressUsage } from "./addressUsage";
import { addressError, COUNTER_TYPES, fieldsOf, symbolAt, TIMER_TYPES } from "../elementFields";
import { typeOfField } from "../numberTypes";
import { rungElements } from "../ladderPlace";

export interface ReplaceScope {
  /** Left out: every program. */
  programId?: string;
  /** Left out: every network of the program. */
  rungIds?: string[];
}

export interface ReplacePlace {
  programId: string;
  programName: string;
  rungId: string;
  network: number;
  elementId: string;
  role: string;
  before: string;
  after: string;
  error: string;
}

export interface ReplacePlan {
  places: ReplacePlace[];
  /** Why nothing can be replaced yet; "" when it can. */
  error: string;
  notes: string[];
  /** New networks by program id. */
  changes: Map<string, Rung[]>;
  /** The tag of the old address, when it can go to the new one. */
  tag: PlcSymbol | null;
}

const BIT_AREAS = ["discrete", "coil", "memory_bit"];

const inScope = (scope: ReplaceScope, programId: string, rungId: string) =>
  (!scope.programId || scope.programId === programId) &&
  (!scope.rungIds || scope.rungIds.includes(rungId));

const same = (a: Address, b: Address) =>
  a.area === b.area && a.index === b.index && (a.bit ?? null) === (b.bit ?? null);

/** Does this address of an element take part, when `from` is replaced? */
function covers(from: Address, a: Address): boolean {
  if (a.area !== from.area || a.index !== from.index) return false;
  return from.bit == null || a.bit === from.bit;
}

function mapFor(from: Address, to: Address): AddressMap {
  const old = bankOf(from);
  const next = bankOf(to);
  if (old && next && old.kind === next.kind) {
    return { [old.kind]: (n: number) => (n === old.number ? next.number : n) };
  }
  return {
    address: (a) => {
      if (!covers(from, a)) return a;
      // R10 → R20 takes R10.3 to R20.3.
      return from.bit == null && a.bit != null ? { area: to.area, index: to.index, bit: a.bit } : { ...to };
    },
  };
}

const places = (n: number) => (n === 1 ? t("1 miejscu") : t("{0} miejscach", n));

function whereText(usages: AddressUsage[]): string {
  const names = [...new Set(usages.map((u) => t("{0}, Network {1}", u.programName, u.network)))];
  return names.slice(0, 3).join("; ") + (names.length > 3 ? "…" : "");
}

export function planReplace(
  units: PlcProgramUnit[],
  from: Address,
  to: Address,
  scope: ReplaceScope,
  symbols: PlcSymbol[],
  memory: MemoryConfig,
): ReplacePlan {
  const plan: ReplacePlan = { places: [], error: "", notes: [], changes: new Map(), tag: null };
  const [old, next] = [formatAddress(from), formatAddress(to)];
  if (same(from, to)) return { ...plan, error: t("Oba adresy są takie same.") };

  const oldBank = bankOf(from);
  const newBank = bankOf(to);
  const renumber = !!oldBank && oldBank.kind === newBank?.kind;
  if (renumber && oldBank.number === newBank!.number) {
    return { ...plan, error: t("To ten sam timer albo licznik.") };
  }
  if (oldBank && !renumber) {
    // Only what reads this one address: the block itself keeps its number.
    plan.notes.push(t("Blok, do którego należy {0}, zachowa swój numer. Zmienią się tylko miejsca, które go czytają.", old));
  }
  const map = mapFor(from, to);
  // An address in a bank is an ordinary one here, unless the block moves.
  const change = (el: LadderElement) =>
    oldBank && !renumber ? mapPlain(el, map) : mapElement(el, map);

  for (const unit of units) {
    const rungs = mapRungs(unit.program.rungs, (el) => el);
    let touched = false;
    unit.program.rungs.forEach((rung, i) => {
      if (!inScope(scope, unit.id, rung.id)) return;
      const [after] = mapRungs([rung], change);
      const olds = rungElements(rung);
      rungElements(after!).forEach((el, k) => {
        const faults = faultsOf(el, memory);
        const uses = elementUses(olds[k]!);
        elementUses(el).forEach((use, u) => {
          const was = uses[u]!.address;
          if (same(was, use.address)) return;
          touched = true;
          const lost = was.bit != null && use.address.bit != null && BIT_AREAS.includes(use.address.area);
          plan.places.push({
            programId: unit.id,
            programName: unit.name,
            rungId: rung.id,
            network: i + 1,
            elementId: el.id,
            role: uses[u]!.role,
            before: formatAddress(was),
            after: lost ? next : formatAddress(use.address),
            error: lost
              ? t("{0} to bit rejestru, a {1} nie jest rejestrem.", formatAddress(was), next)
              : (faults.get(formatAddress(use.address)) ?? ""),
          });
        });
      });
      rungs[i] = after!;
    });
    if (touched) plan.changes.set(unit.id, rungs);
  }

  const { usages } = collectProgramUsage(units);
  const outside = (u: AddressUsage) => !inScope(scope, u.programId, u.rungId);
  const oldLeft = usages.filter((u) => outside(u) && isUse(u, from, renumber));
  const newUsed = usages.filter((u) => isUse(u, to, renumber));

  if (plan.places.length === 0) plan.error = t("W tym zakresie nic nie używa adresu {0}.", old);
  else if (renumber) {
    const size = oldBank.kind === "timer" ? memory.timers : memory.counters;
    const isBlock = (u: AddressUsage) =>
      (oldBank.kind === "timer" ? (TIMER_TYPES as readonly string[]) : COUNTER_TYPES).includes(u.elementKind);
    const owner = newUsed.find((u) => isBlock(u) && ownNumber(u, newBank!.kind, newBank!.number, units));
    if (newBank!.number >= size) plan.error = t("{0} jest poza zakresem 0–{1}. Zwiększ go w Memory Allocation.", next, Math.max(0, size - 1));
    else if (owner) plan.error = t("{0} jest już zajęty: {1}, Network {2}.", next, owner.programName, owner.network);
  }
  const bad = plan.places.find((p) => p.error);
  if (!plan.error && bad) plan.error = bad.error;

  if (oldLeft.length) {
    plan.notes.push(t("Poza tym zakresem {0} zostaje w {1}: {2}.", old, places(oldLeft.length), whereText(oldLeft)));
  }
  if (newUsed.length && !renumber) {
    plan.notes.push(t("{0} jest już używany w {1}: {2}.", next, places(newUsed.length), whereText(newUsed)));
  }
  const tag = oldBank || from.bit != null || to.bit != null || newBank ? null : symbolAt(symbols, from);
  if (tag && oldLeft.length === 0 && !symbolAt(symbols, to) && sameSize(from, to)) plan.tag = tag;
  return plan;
}

const sameSize = (a: Address, b: Address) => BIT_AREAS.includes(a.area) === BIT_AREAS.includes(b.area);

function isUse(u: AddressUsage, a: Address, wholeBlock: boolean): boolean {
  if (!wholeBlock) return covers(a, u.address) || (a.bit != null && same(u.address, { area: a.area, index: a.index }));
  const [mine, wanted] = [bankOf(u.address), bankOf(a)];
  return !!mine && !!wanted && mine.kind === wanted.kind && mine.number === wanted.number;
}

function ownNumber(u: AddressUsage, kind: "timer" | "counter", n: number, units: PlcProgramUnit[]): boolean {
  const rung = units.find((x) => x.id === u.programId)?.program.rungs.find((r) => r.id === u.rungId);
  const el = rung && rungElements(rung).find((e) => e.id === u.elementId);
  return !!el && (el as unknown as Record<string, unknown>)[`${kind}_index`] === n;
}

/** Faults of an element by the address that has them. */
function faultsOf(el: LadderElement, memory: MemoryConfig): Map<string, string> {
  const out = new Map<string, string>();
  for (const f of fieldsOf(el.type)) {
    const a = (el as unknown as Record<string, unknown>)[f.key] as Address | null | undefined;
    if ((f.kind !== "bit" && f.kind !== "word") || !a) continue;
    const error = addressError(a, f.kind, memory, typeOfField(el, f.key));
    if (error) out.set(formatAddress(a), error);
  }
  return out;
}

function mapPlain(el: LadderElement, map: AddressMap): LadderElement {
  const out = { ...el } as unknown as Record<string, unknown>;
  for (const { key, kind } of fieldsOf(el.type)) {
    if ((kind === "bit" || kind === "word") && out[key] && (out[key] as Address).area !== "constant") out[key] = map.address!(out[key] as Address);
  }
  return out as unknown as LadderElement;
}
