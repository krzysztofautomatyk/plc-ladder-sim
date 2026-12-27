/**
 * Geometry and measuring for the time chart. Pure: samples in, SVG paths and
 * numbers out. A value holds until the next sample, as in the PLC.
 */

export interface Samples {
  /** Time of each sample in ms, never falling. */
  ms: number[];
  /** The PLC did not run just before this sample. */
  breaks: boolean[];
  /** One row for each signal; `null` before the signal was chosen. */
  values: (number | null)[][];
}

/** Samples kept: as many as the PLC side keeps. */
export const MAX_SAMPLES = 12_000;

export const noSamples = (rows = 0): Samples => ({
  ms: [],
  breaks: [],
  values: Array.from({ length: rows }, () => []),
});

/** New samples go to the end, and the oldest ones over the limit are dropped. */
export function append(to: Samples, more: { ms: number[]; starts: number[]; values: (number | null)[][] }): Samples {
  const starts = new Set(more.starts);
  const cut = Math.max(0, to.ms.length + more.ms.length - MAX_SAMPLES);
  return {
    ms: [...to.ms, ...more.ms].slice(cut),
    breaks: [...to.breaks, ...more.ms.map((_, i) => starts.has(i))].slice(cut),
    values: more.values.map((row, i) => [...(to.values[i] ?? []), ...row].slice(cut)),
  };
}

/** Index of the last sample at or before `t`, or -1. */
export function sampleAt(ms: number[], t: number): number {
  let lo = 0;
  let hi = ms.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (ms[mid]! <= t) lo = mid + 1;
    else hi = mid;
  }
  return lo - 1;
}

/** The value seen at `t`; `null` where nothing is known. */
export function valueAt(s: Samples, row: number, t: number): number | null {
  const i = sampleAt(s.ms, t);
  if (i < 0 || (s.breaks[i + 1] && t > s.ms[i]!)) return null;
  return s.values[row]?.[i] ?? null;
}

/** Smallest and largest value on the visible part. */
export function valueRange(s: Samples, row: number, t0: number, t1: number): [number, number] | null {
  const values = s.values[row] ?? [];
  let range: [number, number] | null = null;
  for (let i = Math.max(0, sampleAt(s.ms, t0)); i < values.length && s.ms[i]! <= t1; i++) {
    const v = values[i];
    if (v == null) continue;
    range = range ? [Math.min(range[0], v), Math.max(range[1], v)] : [v, v];
  }
  return range;
}

/**
 * Step line of one signal. Samples that fall on one pixel become one upright
 * stroke from the smallest to the largest, so a pulse of one scan always shows.
 * `areas` closes the line down to `floor`, for a light fill.
 */
export function stepPath(
  s: Samples,
  row: number,
  view: { t0: number; t1: number; width: number },
  y: (value: number) => number,
  floor: number,
): { line: string; area: string } {
  const values = s.values[row] ?? [];
  const span = view.t1 - view.t0;
  const px = (t: number) => Math.round(Math.min(1, Math.max(0, (t - view.t0) / span)) * view.width * 2) / 2;
  let line = "";
  let area = "";
  /** Where the pen is, and the pixel column that is being collected. */
  let pen: { x: number; y: number } | null = null;
  let column: { x: number; low: number; high: number; last: number } | null = null;
  const flush = () => {
    if (!column || !pen) return;
    const { x, low, high, last } = column;
    column = null;
    if (low === pen.y && high === pen.y) return;
    line += `H${x}`;
    area += `H${x}`;
    for (const to of [low, high, last]) {
      if (to === pen.y) continue;
      line += `V${to}`;
      pen.y = to;
    }
    area += `V${last}`;
  };
  const lift = (x: number) => {
    flush();
    if (pen) {
      line += `H${x}`;
      area += `H${x}V${floor}Z`;
    }
    pen = null;
  };
  let end = 0;
  for (let i = Math.max(0, sampleAt(s.ms, view.t0)); i < values.length && s.ms[i]! <= view.t1; i++) {
    const v = values[i];
    const x = px(s.ms[i]!);
    if (s.breaks[i] || v == null) lift(end);
    end = x;
    if (v == null) continue;
    const at = Math.round(y(v) * 10) / 10;
    if (!pen) {
      line += `M${x} ${at}`;
      area += `M${x} ${floor}V${at}`;
      pen = { x, y: at };
      continue;
    }
    if (column && (column as { x: number }).x !== x) flush();
    const c = column as { x: number; low: number; high: number; last: number } | null;
    column = c
      ? { x, low: Math.min(c.low, at), high: Math.max(c.high, at), last: at }
      : { x, low: at, high: at, last: at };
  }
  // The value still holds until the next sample, if that lies beyond the view.
  const next = sampleAt(s.ms, view.t1) + 1;
  lift(next < s.ms.length && !s.breaks[next] ? view.width : end);
  return { line, area };
}

/** How long the value at `t` lasts. `open`: its beginning or its end is not known. */
export function spanAt(s: Samples, row: number, t: number): { from: number; to: number; open: boolean } | null {
  const values = s.values[row] ?? [];
  const at = sampleAt(s.ms, t);
  const v = values[at];
  if (v == null || valueAt(s, row, t) === null) return null;
  let from = at;
  while (from > 0 && !s.breaks[from] && values[from - 1] === v) from--;
  let to = at + 1;
  while (to < values.length && !s.breaks[to] && values[to] === v) to++;
  const known = from > 0 && !s.breaks[from] && values[from - 1] != null && to < values.length && !s.breaks[to];
  return { from: s.ms[from]!, to: s.ms[Math.min(to, values.length - 1)]!, open: !known };
}

export interface Edge {
  row: number;
  t: number;
  value: number;
}

/** The newest changes of the given rows, newest first. */
export function lastEdges(s: Samples, rows: number[], limit: number): Edge[] {
  const out: Edge[] = [];
  for (let i = s.ms.length - 1; i > 0 && out.length < limit; i--) {
    if (s.breaks[i]) continue;
    for (const row of rows) {
      const [was, is] = [s.values[row]?.[i - 1], s.values[row]?.[i]];
      if (was != null && is != null && was !== is) out.push({ row, t: s.ms[i]!, value: is });
    }
  }
  return out.slice(0, limit);
}

/** The nearest change of the given rows after (1) or before (-1) `t`. */
export function nextEdge(s: Samples, rows: number[], t: number, step: 1 | -1): number | null {
  for (let i = step > 0 ? sampleAt(s.ms, t) + 1 : sampleAt(s.ms, t - 1); i > 0 && i < s.ms.length; i += step) {
    if (rows.some((r) => s.values[r]?.[i] !== s.values[r]?.[i - 1])) return s.ms[i]!;
  }
  return null;
}

/** Distance between the time marks for a view of that many ms. */
export function tickStep(span: number): number {
  return [200, 500, 1000, 2000, 5000, 10_000].find((step) => span / step <= 6) ?? 15_000;
}
