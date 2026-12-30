/**
 * Faults that the compiler would refuse, found while the program is edited, so
 * they can be shown on the element. The rules mirror `compile` in
 * `src-tauri/src/plc/compiler.rs`; the compiler still has the last word.
 *
 * Addresses outside the allocation are checked too: they are not a compile
 * error, but the properties dialog refuses them.
 */
import { t } from "../i18n/index.svelte";
import type { Address, LadderElement, MemoryConfig, PlcProgramUnit, Rung } from "../types";
import { addressError, fieldsOf } from "./elementFields";
import { typeOfField } from "./numberTypes";
import { rungElements } from "./ladderPlace";

export interface LadderIssue {
  programId: string;
  rungId: string;
  /** Network number as in the diagram header. */
  network: number;
  elementId: string | null;
  text: string;
}

function structureIssues(rung: Rung): { elementId: string | null; text: string }[] {
  const branches = rung.or_branches ?? [];
  if (rung.elements.length === 0 && branches.length === 0) {
    return [{ elementId: null, text: t("Sieć jest pusta. Wstaw element albo usuń sieć.") }];
  }
  const out: { elementId: string | null; text: string }[] = [];
  if (branches.some((b) => b.length === 0)) {
    out.push({ elementId: null, text: t("Gałąź równoległa jest pusta.") });
  }
  for (const n of rung.elements) {
    if (n.type === "parallel" && (n.branches.length === 0 || n.branches.some((b) => b.length === 0))) {
      out.push({ elementId: n.id, text: t("Gałąź równoległa jest pusta.") });
    }
  }
  return out;
}

function addressIssues(el: LadderElement, memory: MemoryConfig): string[] {
  const values = el as unknown as Record<string, unknown>;
  return fieldsOf(el.type).flatMap((f) => {
    const value = values[f.key];
    if ((f.kind !== "bit" && f.kind !== "word") || value == null) return [];
    return addressError(value as Address, f.kind, memory, typeOfField(el, f.key)) ?? [];
  });
}

/**
 * `called` names the programs that run. Only they share the numbers of timers
 * and counters; without it all of them do.
 */
export function lintPrograms(
  programs: PlcProgramUnit[],
  memory: MemoryConfig,
  called?: ReadonlySet<string>,
): LadderIssue[] {
  const issues: LadderIssue[] = [];
  const timers = new Map<number, string>();
  const counters = new Map<number, string>();

  for (const unit of programs) {
    unit.program.rungs.forEach((rung, i) => {
      // The compiler skips a disabled network.
      if (rung.enabled === false) return;
      const add = (elementId: string | null, text: string) =>
        issues.push({ programId: unit.id, rungId: rung.id, network: i + 1, elementId, text });
      for (const s of structureIssues(rung)) add(s.elementId, s.text);
      for (const el of rungElements(rung)) {
        for (const text of addressIssues(el, memory)) add(el.id, text);
        const claims: [Map<number, string>, string, number][] = [];
        if ("timer_index" in el) claims.push([timers, "T", el.timer_index]);
        if ("counter_index" in el) claims.push([counters, "C", el.counter_index]);
        for (const [owners, letter, n] of claims) {
          if (called && !called.has(unit.id)) continue;
          const first = owners.get(n);
          if (first) add(el.id, t("{0} jest już zajęty: {1}. Zmień numer.", `${letter}${n}`, first));
          else owners.set(n, t("{0}, Network {1}", unit.name, i + 1));
        }
      }
    });
  }
  return issues;
}

/** Who else has a timer or counter number, for `FieldContext.instanceOwner`. */
export function instanceOwner(
  programs: PlcProgramUnit[],
  el: LadderElement,
  number: number,
): string | null {
  const key = "timer_index" in el ? "timer_index" : "counter_index";
  for (const unit of programs) {
    for (const [i, rung] of unit.program.rungs.entries()) {
      for (const other of rungElements(rung)) {
        if (other.id === el.id || !(key in other)) continue;
        if ((other as unknown as Record<string, unknown>)[key] === number) {
          return t("{0}, Network {1}", unit.name, i + 1);
        }
      }
    }
  }
  return null;
}
