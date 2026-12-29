/** Online monitor stroke palette for ladder glyphs. */


export const COL_GREEN = "var(--wire-hot)";
export const COL_OFF = "var(--wire)";

export interface GlyphStrokes {
  strokeIn: string;
  strokeOut: string;
  strokeBody: string;
  fillCoil: string;
  sw: number;
}

export function resolveStrokes(opts: {
  active: boolean;
  powerIn: boolean;
  energized: boolean;
  isCoil: boolean;
}): GlyphStrokes {
  const { active, powerIn, energized, isCoil } = opts;
  const inLit = powerIn || active;
  const lit = active || (isCoil && energized);
  // Everything energized uses the normal green power-flow colour.
  // Outputs (coils) ON in the process image are green too.
  return {
    strokeIn: inLit ? COL_GREEN : COL_OFF,
    strokeOut: isCoil
      ? energized
        ? COL_GREEN
        : active
          ? COL_GREEN
          : COL_OFF
      : active
        ? COL_GREEN
        : COL_OFF,
    strokeBody: isCoil
      ? energized
        ? COL_GREEN
        : active
          ? COL_GREEN
          : COL_OFF
      : active
        ? COL_GREEN
        : COL_OFF,
    fillCoil: energized && isCoil ? "color-mix(in srgb, var(--wire-hot) 22%, transparent)" : "none",
    // Not by colour alone: what conducts is also drawn thicker.
    sw: lit ? 3.5 : 2,
  };
}
