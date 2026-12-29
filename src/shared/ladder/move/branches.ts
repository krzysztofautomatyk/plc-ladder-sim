/** Moves within a branch and out of it. */
import type { LadderElement, ParallelNode, RungNode } from "../../types";
import { isCoilNode } from "../ladderEdit";
import { isParallel, maxBranchWidth, orderContactsThenCoils, unchanged } from "./nodes";
import type { ElementLoc, MoveDir } from "./nodes";

// ── Leading OR ────────────────────────────────────────────────────────────

export function moveFromOr(
  elements: RungNode[],
  orBranches: LadderElement[][],
  loc: Extract<ElementLoc, { kind: "or" }>,
  dir: MoveDir
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const { branch: bi, index: ei } = loc;
  const branch = orBranches[bi];
  if (!branch || !branch[ei]) return unchanged(elements, orBranches);

  if (dir === "left") {
    if (ei <= 0) return unchanged(elements, orBranches);
    return {
      elements,
      or_branches: swapInBranch(orBranches, bi, ei, ei - 1),
    };
  }

  if (dir === "right") {
    if (ei < branch.length - 1) {
      return {
        elements,
        or_branches: swapInBranch(orBranches, bi, ei, ei + 1),
      };
    }
    // Last in THIS branch — only exit if at the right edge of the WHOLE OR block.
    // Short branches that are narrower than siblings stay put (no "jump past OR").
    const width = maxBranchWidth(orBranches);
    if (ei < width - 1) {
      return unchanged(elements, orBranches);
    }
    return exitOrToSeries(elements, orBranches, bi, ei);
  }

  if (dir === "up" || dir === "down") {
    const d = dir === "up" ? -1 : 1;
    return {
      elements,
      or_branches: moveVert(orBranches, bi, ei, d),
    };
  }

  return unchanged(elements, orBranches);
}

function exitOrToSeries(
  elements: RungNode[],
  orBranches: LadderElement[][],
  bi: number,
  ei: number
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const el = orBranches[bi][ei];
  const newBranch = orBranches[bi].filter((_, i) => i !== ei);
  let nextOr = orBranches.map((b, i) => (i === bi ? newBranch : b));
  nextOr = nextOr.filter((b) => b.length > 0);
  // Place at start of contact rail (immediately after OR visually)
  const contacts = elements.filter((n) => !isCoilNode(n));
  const coils = elements.filter(isCoilNode);
  return { elements: [el, ...contacts, ...coils], or_branches: nextOr };
}

// ── Inline parallel ──────────────────────────────────────────────────────

export function moveFromPar(
  elements: RungNode[],
  orBranches: LadderElement[][],
  loc: Extract<ElementLoc, { kind: "par" }>,
  dir: MoveDir
): { elements: RungNode[]; or_branches: LadderElement[][] } {
  const { groupId, groupIndex, branch: bi, index: ei } = loc;
  const group = elements[groupIndex];
  if (!isParallel(group)) return unchanged(elements, orBranches);
  const branch = group.branches[bi];
  if (!branch || !branch[ei]) return unchanged(elements, orBranches);
  const width = maxBranchWidth(group.branches);

  if (dir === "left") {
    if (ei > 0) {
      return {
        elements: swapInParallel(elements, groupId, bi, ei, ei - 1),
        or_branches: orBranches,
      };
    }
    // First in branch → exit BEFORE the parallel group
    return {
      elements: exitParallel(elements, groupId, bi, ei, "before"),
      or_branches: orBranches,
    };
  }

  if (dir === "right") {
    if (ei < branch.length - 1) {
      return {
        elements: swapInParallel(elements, groupId, bi, ei, ei + 1),
        or_branches: orBranches,
      };
    }
    // Last in THIS branch — only exit if at right edge of WHOLE group width.
    // Prevents "› jumps past longer sibling branches".
    if (ei < width - 1) {
      return unchanged(elements, orBranches);
    }
    return {
      elements: exitParallel(elements, groupId, bi, ei, "after"),
      or_branches: orBranches,
    };
  }

  if (dir === "up" || dir === "down") {
    const d = dir === "up" ? -1 : 1;
    const nextBranches = moveVert(group.branches, bi, ei, d);
    if (nextBranches.length === 0) {
      const without = elements.filter((n) => n.id !== groupId);
      const insertAt = Math.min(groupIndex, without.length);
      const next = [...without];
      next.splice(insertAt, 0, branch[ei]);
      return { elements: orderContactsThenCoils(next), or_branches: orBranches };
    }
    return {
      elements: elements.map((n) =>
        isParallel(n) && n.id === groupId ? { ...n, branches: nextBranches } : n
      ),
      or_branches: orBranches,
    };
  }

  return unchanged(elements, orBranches);
}

// ── helpers ──────────────────────────────────────────────────────────────

function swapInBranch(
  branches: LadderElement[][],
  bi: number,
  i: number,
  j: number
): LadderElement[][] {
  return branches.map((b, bii) => {
    if (bii !== bi) return b;
    if (j < 0 || j >= b.length) return b;
    const next = [...b];
    next[i] = b[j];
    next[j] = b[i];
    return next;
  });
}

function swapInParallel(
  nodes: RungNode[],
  groupId: string,
  bi: number,
  i: number,
  j: number
): RungNode[] {
  return nodes.map((n) => {
    if (!isParallel(n) || n.id !== groupId) return n;
    return {
      ...n,
      branches: n.branches.map((b, bii) => {
        if (bii !== bi) return b;
        if (j < 0 || j >= b.length) return b;
        const next = [...b];
        next[i] = b[j];
        next[j] = b[i];
        return next;
      }),
    };
  });
}

/** Vertical move: keep column when possible. */
function moveVert(
  branches: LadderElement[][],
  fromBi: number,
  fromEi: number,
  dir: -1 | 1
): LadderElement[][] {
  const toBi = fromBi + dir;
  if (toBi < 0 || toBi >= branches.length) return branches;
  const from = branches[fromBi];
  const el = from[fromEi];
  const newFrom = from.filter((_, j) => j !== fromEi);
  const to = branches[toBi];
  const insertAt = Math.min(fromEi, to.length);
  const newTo = [...to.slice(0, insertAt), el, ...to.slice(insertAt)];
  const next = branches.map((b, bi) => {
    if (bi === fromBi) return newFrom;
    if (bi === toBi) return newTo;
    return b;
  });
  return next.filter((b) => b.length > 0);
}

function exitParallel(
  nodes: RungNode[],
  groupId: string,
  bi: number,
  ei: number,
  place: "before" | "after"
): RungNode[] {
  const gi = nodes.findIndex((n) => isParallel(n) && n.id === groupId);
  if (gi < 0) return nodes;
  const group = nodes[gi] as ParallelNode;
  const el = group.branches[bi][ei];
  const newBranch = group.branches[bi].filter((_, j) => j !== ei);
  let newBranches = group.branches.map((b, bii) => (bii === bi ? newBranch : b));
  newBranches = newBranches.filter((b) => b.length > 0);

  const next = [...nodes];
  if (newBranches.length === 0) {
    next.splice(gi, 1);
    next.splice(gi, 0, el);
  } else {
    next[gi] = { ...group, branches: newBranches };
    next.splice(place === "before" ? gi : gi + 1, 0, el);
  }
  return orderContactsThenCoils(next);
}
