/**
 * Address usage index for the project's ladder programs.
 *
 * One place extracts every process-image address referenced by the ladder AST:
 * contacts/coils, function-block operands and timer/counter instances. It feeds
 * both the Process image "only used in program" filter and Edit → Search usage.
 */
import { t } from "../../i18n/index.svelte";
import type {
  Address,
  LadderElement,
  MemArea,
  PlcProgramUnit,
  PlcSymbol,
  RungNode,
} from "../../types";
import {
  counterDoneAddress,
  formatAddress,
  parseVarString,
  timerDoneAddress,
} from "./addressFormat";

import { fieldsOf } from "../elementFields";
import { doublesOf, secondWord } from "../numberTypes";

export interface AddressUsage {
  programId: string;
  programName: string;
  rungId: string;
  /** 1-based network number shown in the editor. */
  network: number;
  rungComment: string;
  rungEnabled: boolean;
  elementId: string;
  elementKind: LadderElement["type"];
  /** Per-element label override from `program.metadata["lbl:<id>"]`. */
  elementLabel: string;
  /** What this instruction does with the address (styk NO, wejście MOVE…). */
  role: string;
  address: Address;
  addressDisplay: string;
}

export interface ProgramUsage {
  usages: AddressUsage[];
  /** Unique, sorted process-image indexes per memory area. */
  byArea: Record<MemArea, number[]>;
}

export const MEM_AREAS: MemArea[] = [
  "discrete",
  "coil",
  "memory_bit",
  "holding",
  "memory_word",
  "input_reg",
];

interface AddressUse {
  address: Address;
  role: string;
}

/** What one element does with which address. A constant is no address. */
export function elementUses(el: LadderElement): AddressUse[] {
  return operandUses(el).filter((use) => use.address.area !== "constant");
}

function operandUses(el: LadderElement): AddressUse[] {
  switch (el.type) {
    case "contact_no":
      return [{ address: el.address, role: t("Styk zwierny (NO)") }];
    case "contact_nc":
      return [{ address: el.address, role: t("Styk rozwierny (NC)") }];
    case "contact_rising":
      return [{ address: el.address, role: t("Zbocze narastające") }];
    case "contact_falling":
      return [{ address: el.address, role: t("Zbocze opadające") }];
    case "coil":
      return [{ address: el.address, role: t("Cewka") }];
    case "coil_negated":
      return [{ address: el.address, role: t("Cewka zanegowana") }];
    case "coil_set":
      return [{ address: el.address, role: t("Ustaw (SET)") }];
    case "coil_reset":
      return [{ address: el.address, role: t("Kasuj (RESET)") }];
    case "ton":
    case "tof":
    case "tp": {
      const uses: AddressUse[] = [
        {
          address: timerDoneAddress(el.timer_index),
          role: `Timer T${el.timer_index}`,
        },
      ];
      if (el.done_address) uses.push({ address: el.done_address, role: t("Wyjście Q") });
      return uses;
    }
    case "rto": {
      const uses: AddressUse[] = [
        {
          address: timerDoneAddress(el.timer_index),
          role: `Timer T${el.timer_index}`,
        },
      ];
      if (el.done_address) uses.push({ address: el.done_address, role: t("Wyjście Q") });
      if (el.reset_address) uses.push({ address: el.reset_address, role: t("Wejście R") });
      return uses;
    }
    case "ctu": {
      const uses: AddressUse[] = [
        {
          address: counterDoneAddress(el.counter_index),
          role: `Licznik C${el.counter_index}`,
        },
      ];
      if (el.done_address) uses.push({ address: el.done_address, role: t("Wyjście Q") });
      if (el.reset_address) uses.push({ address: el.reset_address, role: t("Wejście R") });
      return uses;
    }
    case "ctd": {
      const uses: AddressUse[] = [
        {
          address: counterDoneAddress(el.counter_index),
          role: `Licznik C${el.counter_index}`,
        },
      ];
      if (el.done_address) uses.push({ address: el.done_address, role: t("Wyjście Q") });
      if (el.load_address) uses.push({ address: el.load_address, role: t("Wejście LD") });
      return uses;
    }
    case "ctud": {
      const uses: AddressUse[] = [
        { address: counterDoneAddress(el.counter_index), role: `Licznik C${el.counter_index}` },
      ];
      if (el.down_address) uses.push({ address: el.down_address, role: t("Wejście CD") });
      if (el.reset_address) uses.push({ address: el.reset_address, role: t("Wejście R") });
      if (el.load_address) uses.push({ address: el.load_address, role: t("Wejście LD") });
      if (el.done_address) uses.push({ address: el.done_address, role: t("Wyjście QU") });
      if (el.zero_address) uses.push({ address: el.zero_address, role: t("Wyjście QD") });
      return uses;
    }
    case "convert":
      return [
        { address: el.source, role: t("CONV wejście") },
        { address: el.dest, role: t("CONV wyjście") },
      ];
    case "math":
      return [
        { address: el.a, role: `MATH ${el.op.toUpperCase()} A` },
        { address: el.b, role: `MATH ${el.op.toUpperCase()} B` },
        { address: el.dest, role: `MATH ${el.op.toUpperCase()} wynik` },
      ];
    case "move":
      return [
        { address: el.source, role: t("MOVE wejście") },
        { address: el.dest, role: t("MOVE wyjście") },
      ];
    case "compare":
      return [
        { address: el.a, role: t("Porównanie A") },
        { address: el.b, role: t("Porównanie B") },
      ];
    case "bistable":
      return [
        { address: el.address, role: `${el.op.toUpperCase()} Q` },
        { address: el.other_address, role: el.op === "sr" ? "SR R1" : "RS S1" },
      ];
    case "function":
      return fieldsOf(el).flatMap(({ key, label }) => {
        const address = (el as unknown as Record<string, Address | null | undefined>)[key];
        return address ? [{ address, role: `${el.op.toUpperCase()}: ${label}` }] : [];
      });
    case "edge":
    case "wire":
      return [];
  }
}

function collectElements(
  elements: LadderElement[],
  programId: string,
  programName: string,
  rungId: string,
  network: number,
  rungComment: string,
  rungEnabled: boolean,
  metadata: Record<string, string>,
  out: AddressUsage[],
): void {
  for (const el of elements) {
    const elementLabel = (metadata[`lbl:${el.id}`] ?? "").trim();
    const second = doublesOf(el).map(({ address }) => ({ address: secondWord(address), role: t("Dolne słowo liczby 32-bitowej") }));
    for (const use of [...elementUses(el), ...second]) {
      out.push({
        programId,
        programName,
        rungId,
        network,
        rungComment,
        rungEnabled,
        elementId: el.id,
        elementKind: el.type,
        elementLabel,
        role: use.role,
        address: { ...use.address },
        addressDisplay: formatAddress(use.address),
      });
    }
  }
}

function collectNodes(
  nodes: RungNode[],
  programId: string,
  programName: string,
  rungId: string,
  network: number,
  rungComment: string,
  rungEnabled: boolean,
  metadata: Record<string, string>,
  out: AddressUsage[],
): void {
  for (const node of nodes) {
    if (node.type === "parallel") {
      for (const branch of node.branches) {
        collectElements(
          branch,
          programId,
          programName,
          rungId,
          network,
          rungComment,
          rungEnabled,
          metadata,
          out,
        );
      }
    } else {
      collectElements(
        [node],
        programId,
        programName,
        rungId,
        network,
        rungComment,
        rungEnabled,
        metadata,
        out,
      );
    }
  }
}

/** Extract every address usage of every program unit, preserving project order. */
export function collectProgramUsage(units: PlcProgramUnit[]): ProgramUsage {
  const usages: AddressUsage[] = [];
  for (const unit of units) {
    const program = unit.program;
    program.rungs.forEach((rung, rungIndex) => {
      const network = rungIndex + 1;
      const shared = [
        unit.id,
        unit.name,
        rung.id,
        network,
        rung.comment,
        rung.enabled !== false,
        program.metadata ?? {},
      ] as const;
      for (const branch of rung.or_branches ?? []) {
        collectElements(branch, ...shared, usages);
      }
      collectNodes(rung.elements ?? [], ...shared, usages);
    });
  }

  const areaSets = new Map<MemArea, Set<number>>(
    MEM_AREAS.map((area) => [area, new Set<number>()]),
  );
  for (const usage of usages) {
    areaSets.get(usage.address.area)?.add(usage.address.index);
  }
  const byArea = {} as Record<MemArea, number[]>;
  for (const area of MEM_AREAS) {
    byArea[area] = [...(areaSets.get(area) ?? [])].sort((a, b) => a - b);
  }
  return { usages, byArea };
}

function matchesAddress(address: Address, target: Address, queryHasBit: boolean): boolean {
  if (address.area !== target.area || address.index !== target.index) return false;
  if (!queryHasBit || target.bit == null) return true;
  // A bit query also finds whole-word instructions that read or write that word.
  return address.bit == null || address.bit === target.bit;
}

/**
 * Find usages for an address (I0, Q4, R20, R20.3, T0, C1, TV0…) or a tag name.
 * Numeric addresses use exact address semantics (R2 does not match R20); names
 * and free text search tags, network comments, labels and instruction roles.
 */
export function searchProgramUsage(
  usage: ProgramUsage,
  query: string,
  symbols: PlcSymbol[] = [],
): AddressUsage[] {
  const raw = query.trim();
  if (!raw) return [];

  const parsed = parseVarString(raw);
  if (parsed) {
    const hasBit = parsed.bit != null;
    return usage.usages.filter((u) => matchesAddress(u.address, parsed.address, hasBit));
  }

  const q = raw.toLowerCase();
  const matchingSymbols = symbols.filter((s) => {
    const name = (s.name ?? "").toLowerCase();
    const comment = (s.comment ?? "").toLowerCase();
    return name.includes(q) || comment.includes(q);
  });

  // A tag-name or tag-comment hit is a direct answer; use its address instead of
  // returning every unrelated element whose network comment happens to match.
  if (matchingSymbols.length > 0) {
    const symbolKeys = new Set(
      matchingSymbols.map((s) => `${s.area}:${s.index}`),
    );
    return usage.usages.filter((u) => symbolKeys.has(`${u.address.area}:${u.address.index}`));
  }

  return usage.usages.filter((u) => {
    const text = [
      u.addressDisplay,
      u.programName,
      u.rungComment,
      u.elementLabel,
      u.role,
      u.elementKind,
    ]
      .join(" ")
      .toLowerCase();
    return text.includes(q);
  });
}

/** Look up whether an index of a process-image area is referenced by the program. */
export function isAreaIndexUsed(usage: ProgramUsage, area: MemArea, index: number): boolean {
  return usage.byArea[area]?.includes(index) ?? false;
}
