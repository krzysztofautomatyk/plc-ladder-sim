/**
 * Moving an element of a network: the only place that knows the rules.
 *
 * Visual layout (left → right on canvas):
 *   [ leading OR block ] → [ series contacts / inline parallel ] → [ coils ]
 *
 * Rules (TIA-like, match what the user SEES):
 * 1. ‹ / › move along one horizontal rail (one OR/∥ branch row).
 * 2. ▲ / ▼ change branch row, keeping column when possible.
 * 3. Never jump over an inline parallel group (enter it instead of swapping past).
 * 4. Exit a parallel/OR block only at the RIGHT edge of the WHOLE block
 *    (max branch width), not merely "last element of a short branch".
 * 5. Enter leading OR only from the true left edge of the series array
 *    (after checking an immediate parallel neighbor).
 * 6. Coils stay on the right rail; ▲/▼ reorder the coil stack.
 */
import type { LadderElement, RungNode } from "../types";
import { moveFromOr, moveFromPar } from "./move/branches";
import { findInRung } from "./move/nodes";
import type { MoveDir, MoveOpts } from "./move/nodes";
import { moveFromSeries } from "./move/series";

export type { ElementLoc, MoveDir, MoveOpts } from "./move/nodes";
export { findInRung } from "./move/nodes";

// ── Public API ────────────────────────────────────────────────────────────

export function canMoveInRung(
  elements: RungNode[],
  orBranches: LadderElement[][],
  id: string,
  dir: MoveDir,
  opts?: MoveOpts
): boolean {
  const next = moveInRung(elements, orBranches, id, dir, opts);
  if (!next) return false;
  return (
    JSON.stringify(next.elements) !== JSON.stringify(elements) ||
    JSON.stringify(next.or_branches) !== JSON.stringify(orBranches)
  );
}

/**
 * Apply a visual move. Returns null if the element is not found;
 * returns same references if the move is a no-op at the boundary.
 */
export function moveInRung(
  elements: RungNode[],
  orBranches: LadderElement[][],
  id: string,
  dir: MoveDir,
  opts?: MoveOpts
): { elements: RungNode[]; or_branches: LadderElement[][] } | null {
  const loc = findInRung(elements, orBranches, id);
  if (!loc) return null;

  switch (loc.kind) {
    case "or":
      return moveFromOr(elements, orBranches, loc, dir);
    case "series":
      return moveFromSeries(elements, orBranches, loc, dir, opts);
    case "par":
      return moveFromPar(elements, orBranches, loc, dir);
  }
}
