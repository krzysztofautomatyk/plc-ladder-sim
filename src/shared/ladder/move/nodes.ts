/** Finding, copying and removing one element of a network. */
import type { LadderElement, ParallelNode, RungNode } from "../../types";
import { isCoilNode } from "../ladderEdit";

export type MoveDir = "left" | "right" | "up" | "down";

export type ElementLoc =
  | { kind: "series"; index: number }
  | { kind: "or"; branch: number; index: number }
  | { kind: "par"; groupId: string; groupIndex: number; branch: number; index: number };

export type MoveOpts = {
  /**
   * Leading OR enter mode:
   * - number ≥ 0 → APPEND to that branch (AND series, right end of the row)
   * - null / undefined → NEW branch at the bottom (OR alternative)
   */
  orBranchHint?: number | null;
  /**
   * Inline parallel enter mode (same rules as orBranchHint).
   * Only applied when parGroupHint matches the group being entered (or is null).
   */
  parBranchHint?: number | null;
  /** Optional group id — if set, parBranchHint only applies to this group. */
  parGroupHint?: string | null;
};

export function isParallel(n: RungNode): n is ParallelNode {
  return n.type === "parallel";
}

export function asElement(n: RungNode): LadderElement | null {
  if (n.type === "parallel") return null;
  return n as LadderElement;
}

export function maxBranchWidth(branches: LadderElement[][]): number {
  let m = 0;
  for (const b of branches) if (b.length > m) m = b.length;
  return m;
}

export function orderContactsThenCoils(nodes: RungNode[]): RungNode[] {
  return [...nodes.filter((n) => !isCoilNode(n)), ...nodes.filter(isCoilNode)];
}

function deepCloneLocResult(
  elements: RungNode[],
  orBranches: LadderElement[][]
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  return {
    elements: elements.map((n) =>
      isParallel(n) ? { ...n, branches: n.branches.map((b) => [...b]) } : { ...n }
    ),
    or_branches: orBranches.map((b) => [...b]),
  };
}

export function unchanged(
  elements: RungNode[],
  orBranches: LadderElement[][]
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  return { elements, or_branches: orBranches };
}

// ── Locate ────────────────────────────────────────────────────────────────

/** Locate an element (or top-level parallel group id). */
export function findInRung(
  elements: RungNode[],
  orBranches: LadderElement[][],
  id: string
): ElementLoc | null {
  for (let bi = 0; bi < orBranches.length; bi++) {
    const ei = orBranches[bi].findIndex((e) => e.id === id);
    if (ei >= 0) return { kind: "or", branch: bi, index: ei };
  }
  for (let i = 0; i < elements.length; i++) {
    const n = elements[i];
    if (n.id === id) return { kind: "series", index: i };
    if (isParallel(n)) {
      for (let bi = 0; bi < n.branches.length; bi++) {
        const ei = n.branches[bi].findIndex((e) => e.id === id);
        if (ei >= 0)
          return {
            kind: "par",
            groupId: n.id,
            groupIndex: i,
            branch: bi,
            index: ei,
          };
      }
    }
  }
  return null;
}

function nodeAt(
  elements: RungNode[],
  orBranches: LadderElement[][],
  loc: ElementLoc,
): LadderElement | null {
  if (loc.kind === "or") return orBranches[loc.branch]?.[loc.index] ?? null;
  if (loc.kind === "series") {
    const node = elements[loc.index];
    return node && node.type !== "parallel" ? node : null;
  }
  const group = elements[loc.groupIndex];
  if (!group || group.type !== "parallel") return null;
  return group.branches[loc.branch]?.[loc.index] ?? null;
}

function removeElementAt(
  elements: RungNode[],
  orBranches: LadderElement[][],
  loc: ElementLoc,
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  if (loc.kind === "or") {
    const branches = orBranches
      .map((b, bi) => (bi === loc.branch ? b.filter((_, i) => i !== loc.index) : b))
      .filter((b) => b.length > 0);
    return { elements, or_branches: branches };
  }
  if (loc.kind === "series") {
    return {
      elements: elements.filter((_, i) => i !== loc.index),
      or_branches: orBranches,
    };
  }
  const next: RungNode[] = [];
  for (const n of elements) {
    if (n.type !== "parallel" || n.id !== loc.groupId) {
      next.push(n);
      continue;
    }
    const branches = n.branches
      .map((b, bi) => (bi === loc.branch ? b.filter((_, i) => i !== loc.index) : b))
      .filter((b) => b.length > 0);
    if (branches.length === 0) continue;
    // One branch left: keep the rung flat instead of a pointless 1-branch group.
    if (branches.length === 1) next.push(...branches[0]);
    else next.push({ ...n, branches });
  }
  return { elements: next, or_branches: orBranches };
}
