/** Moves within the main line of a network and out of it. */
import type { LadderElement, ParallelNode, RungNode } from "../../types";
import { isCoilNode } from "../ladderEdit";
import { asElement, isParallel, unchanged } from "./nodes";
import type { ElementLoc, MoveDir, MoveOpts } from "./nodes";

// ── Main series ───────────────────────────────────────────────────────────

export function moveFromSeries(
  elements: RungNode[],
  orBranches: LadderElement[][],
  loc: Extract<ElementLoc, { kind: "series" }>,
  dir: MoveDir,
  opts?: MoveOpts
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const i = loc.index;
  const node = elements[i];
  if (!node) return unchanged(elements, orBranches);
  // Preserve null = "no selection → new bottom branch". Do NOT default to 0.
  const orHint = opts?.orBranchHint;
  const parHint = opts?.parBranchHint;
  const parGroup = opts?.parGroupHint;

  // Whole parallel group: only left/right swap with non-group logic neighbors
  if (isParallel(node)) {
    if (dir === "up" || dir === "down") return unchanged(elements, orBranches);
    const d = dir === "left" ? -1 : 1;
    const j = i + d;
    if (j < 0 || j >= elements.length) return unchanged(elements, orBranches);
    // Never swap a parallel group past a coil rail boundary incorrectly
    return {
      elements: swapSeries(elements, i, j),
      or_branches: orBranches,
    };
  }

  // Coils: L/R among coils; U/D reorder coil stack (visual vertical)
  if (isCoilNode(node)) {
    return moveCoil(elements, orBranches, i, dir);
  }

  // Contact / FB in series
  if (dir === "left") {
    // 1) Immediate left neighbor first (inline parallel wins over leading OR)
    if (i > 0) {
      const prev = elements[i - 1];
      if (prev && isParallel(prev)) {
        return enterParallel(
          elements,
          orBranches,
          i,
          prev.id,
          "end",
          parHint,
          parGroup
        );
      }
      return {
        elements: swapSeries(elements, i, i - 1),
        or_branches: orBranches,
      };
    }
    // 2) True left edge of series → enter leading OR if present
    if (orBranches.length > 0) {
      return enterLeadingOr(elements, orBranches, i, orHint);
    }
    return unchanged(elements, orBranches);
  }

  if (dir === "right") {
    if (i < elements.length - 1) {
      const next = elements[i + 1];
      if (next && isParallel(next)) {
        // Enter parallel — never jump over the whole OR block
        return enterParallel(
          elements,
          orBranches,
          i,
          next.id,
          "start",
          parHint,
          parGroup
        );
      }
      return {
        elements: swapSeries(elements, i, i + 1),
        or_branches: orBranches,
      };
    }
    return unchanged(elements, orBranches);
  }

  // up/down on series contacts: no-op (only OR/∥/coils use vertical)
  return unchanged(elements, orBranches);
}

function moveCoil(
  elements: RungNode[],
  orBranches: LadderElement[][],
  i: number,
  dir: MoveDir
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const coilIndices = elements
    .map((n, idx) => ({ n, idx }))
    .filter(({ n }) => isCoilNode(n))
    .map(({ idx }) => idx);
  const pos = coilIndices.indexOf(i);
  if (pos < 0) return unchanged(elements, orBranches);

  if (dir === "left" || dir === "right") {
    // Horizontal: only among coils (already on right rail)
    const d = dir === "left" ? -1 : 1;
    const j = i + d;
    if (j < 0 || j >= elements.length) return unchanged(elements, orBranches);
    if (!isCoilNode(elements[j])) return unchanged(elements, orBranches);
    return {
      elements: swapSeries(elements, i, j),
      or_branches: orBranches,
    };
  }

  // Vertical: reorder coil stack (▲ = earlier in stack / higher on screen)
  const d = dir === "up" ? -1 : 1;
  const otherPos = pos + d;
  if (otherPos < 0 || otherPos >= coilIndices.length) {
    return unchanged(elements, orBranches);
  }
  const j = coilIndices[otherPos];
  return {
    elements: swapSeries(elements, i, j),
    or_branches: orBranches,
  };
}

/**
 * Enter leading OR from series.
 *
 * AND (horizontal): if branchIdx is a valid branch index → append to the RIGHT
 * of that row (series contacts in one alternative).
 * OR  (vertical):   if branchIdx is null/undefined → NEW row at the bottom.
 *
 * UX: click an OR branch (highlight) then ‹ from series → AND into that branch.
 *     no selection → new alternative at bottom.
 */
function enterLeadingOr(
  elements: RungNode[],
  orBranches: LadderElement[][],
  seriesIndex: number,
  branchIdx: number | null | undefined
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const node = elements[seriesIndex];
  const el = asElement(node);
  if (!el || isCoilNode(node)) return unchanged(elements, orBranches);
  if (orBranches.length === 0) return unchanged(elements, orBranches);
  const nextElements = elements.filter((_, j) => j !== seriesIndex);

  const andInto =
    typeof branchIdx === "number" &&
    branchIdx >= 0 &&
    branchIdx < orBranches.length;

  if (andInto) {
    // AND: dock on the right of the selected branch
    const nextOr = orBranches.map((b, i) =>
      i === branchIdx ? [...b, el] : b
    );
    return { elements: nextElements, or_branches: nextOr };
  }

  // OR: new alternative at the bottom
  return { elements: nextElements, or_branches: [...orBranches, [el]] };
}

/**
 * Enter inline parallel from series — same AND/OR rules as leading OR.
 * AND only when branchHint is valid (and optional groupHint matches).
 */
function enterParallel(
  elements: RungNode[],
  orBranches: LadderElement[][],
  seriesIndex: number,
  groupId: string,
  _side: "start" | "end",
  branchHint: number | null | undefined = null,
  groupHint: string | null | undefined = null
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const node = elements[seriesIndex];
  const el = asElement(node);
  if (!el || isCoilNode(node)) return unchanged(elements, orBranches);
  const without = elements.filter((_, j) => j !== seriesIndex);
  const gi = without.findIndex((n) => isParallel(n) && n.id === groupId);
  if (gi < 0) return unchanged(elements, orBranches);
  const group = without[gi] as ParallelNode;
  if (group.branches.length === 0) return unchanged(elements, orBranches);

  const hintOk =
    (groupHint == null || groupHint === groupId) &&
    typeof branchHint === "number" &&
    branchHint >= 0 &&
    branchHint < group.branches.length;

  const nextElements = without.map((n, idx) => {
    if (idx !== gi || !isParallel(n)) return n;
    if (hintOk) {
      // AND into selected ∥ branch (right end)
      return {
        ...n,
        branches: n.branches.map((b, bii) =>
          bii === branchHint ? [...b, el] : b
        ),
      };
    }
    // OR: new bottom branch
    return { ...n, branches: [...n.branches, [el]] };
  });
  return { elements: nextElements, or_branches: orBranches };
}

function swapSeries(nodes: RungNode[], i: number, j: number): RungNode[] {
  if (j < 0 || j >= nodes.length) return nodes;
  const a = nodes[i];
  const b = nodes[j];
  // Never swap contact/FB with coil (coils stay on right rail)
  if (!isParallel(a) && !isParallel(b) && isCoilNode(a) !== isCoilNode(b)) {
    return nodes;
  }
  // Never swap a contact past a parallel by accident — caller should enterParallel.
  // Whole-group moves are allowed (both sides may involve parallel).
  const next = [...nodes];
  next[i] = b;
  next[j] = a;
  return next;
}
