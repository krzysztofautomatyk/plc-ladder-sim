/** Two texts line by line: what is the same, what went, what came, and which part of a changed line. */

export interface Line {
  number: number;
  text: string;
  /** The part of a changed line that is another one: from, to. */
  part?: [number, number];
}
export interface LineRow {
  kind: "same" | "changed" | "added" | "removed";
  before: Line | null;
  after: Line | null;
}

/** More pairs of lines than this are not compared one with each other. */
const MOST = 4_000_000;

/** Places of a longest common run of lines, as pairs. */
function common(a: string[], b: string[]): [number, number][] {
  if (!a.length || !b.length || a.length * b.length > MOST) return [];
  const width = b.length + 1;
  const best = new Uint32Array((a.length + 1) * width);
  for (let i = a.length - 1; i >= 0; i--) {
    for (let k = b.length - 1; k >= 0; k--) {
      best[i * width + k] = a[i] === b[k] ? best[(i + 1) * width + k + 1]! + 1 : Math.max(best[(i + 1) * width + k]!, best[i * width + k + 1]!);
    }
  }
  const out: [number, number][] = [];
  for (let i = 0, k = 0; i < a.length && k < b.length; ) {
    if (a[i] === b[k]) out.push([i++, k++]);
    else if (best[(i + 1) * width + k]! >= best[i * width + k + 1]!) i++;
    else k++;
  }
  return out;
}

/** The pairs of the same things in both lists, in order. */
export function matches(a: string[], b: string[]): [number, number][] {
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  const middle = common(a.slice(head, a.length - tail), b.slice(head, b.length - tail)).map(([i, k]): [number, number] => [i + head, k + head]);
  const run = (n: number, from: number, at: number) => Array.from({ length: n }, (_, i): [number, number] => [from + i, at + i]);
  return [...run(head, 0, 0), ...middle, ...run(tail, a.length - tail, b.length - tail)];
}

/** Both lists as rows; between two pairs that are the same, what went stands beside what came. */
export function aligned(a: string[], b: string[]): [number | null, number | null][] {
  const rows: [number | null, number | null][] = [];
  let [i, k] = [0, 0];
  for (const [x, y] of [...matches(a, b), [a.length, b.length] as [number, number]]) {
    while (i < x || k < y) rows.push([i < x ? i++ : null, k < y ? k++ : null]);
    if (x < a.length || y < b.length) rows.push([i++, k++]);
  }
  return rows;
}

function part(a: string, b: string): [[number, number], [number, number]] {
  let from = 0;
  while (from < a.length && from < b.length && a[from] === b[from]) from++;
  let end = 0;
  while (end < a.length - from && end < b.length - from && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  return [[from, a.length - end], [from, b.length - end]];
}

export function diffLines(before: string, after: string): LineRow[] {
  const split = (text: string) => (text ? text.replace(/\r/g, "").split("\n") : []);
  const [a, b] = [split(before), split(after)];
  return aligned(a, b).map(([i, k]) => {
    const left = i === null ? null : { number: i + 1, text: a[i]! };
    const right = k === null ? null : { number: k + 1, text: b[k]! };
    if (!left || !right) return { kind: left ? "removed" : "added", before: left, after: right };
    if (left.text === right.text) return { kind: "same", before: left, after: right };
    const [x, y] = part(left.text, right.text);
    return { kind: "changed", before: { ...left, part: x }, after: { ...right, part: y } };
  });
}
