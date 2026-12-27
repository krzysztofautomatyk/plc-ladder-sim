/** Which cell an arrow key goes to, from where the cells are on the screen. */

export interface CellBox {
  id: string;
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export type ArrowDir = "left" | "right" | "up" | "down";

const midX = (b: CellBox) => (b.left + b.right) / 2;

/**
 * Left and right stay in the row of the cell when it has a neighbour there.
 * Everything else goes to the nearest cell in that direction; the wire is at the
 * same height below the top of each cell, so the tops tell the rows apart.
 */
export function nextCell(boxes: CellBox[], fromId: string, dir: ArrowDir): string | null {
  const from = boxes.find((b) => b.id === fromId);
  if (!from) return boxes[0]?.id ?? null;
  const row = (from.bottom - from.top) / 4;
  let best: string | null = null;
  let bestCost = Infinity;
  for (const b of boxes) {
    if (b === from) continue;
    const dx = midX(b) - midX(from);
    const dy = b.top - from.top;
    const across = dir === "left" || dir === "right";
    const sign = dir === "left" || dir === "up" ? -1 : 1;
    const ahead = (across ? dx : dy) * sign;
    if (ahead <= (across ? 1 : row)) continue;
    const aside = Math.abs(across ? dy : dx);
    // A step to another row must not jump over the cells of this one.
    const cost = across ? ahead + (aside > row ? 10_000 + aside * 4 : 0) : ahead * 4 + aside;
    if (cost < bestCost) {
      bestCost = cost;
      best = b.id;
    }
  }
  return best;
}
