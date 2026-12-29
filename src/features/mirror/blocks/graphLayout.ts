/**
 * Where the boxes and wires of a LAD or FBD network stand. TIA Portal keeps no places in
 * its files, so they are found again: power flows from left to right, a box stands next to
 * what feeds it, and its first input is level with the output that it takes.
 */
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";

export type Shape = "box" | "contact" | "coil" | "rail" | "label";

export interface Pin {
  name: string;
  /** Text in the box; empty for the pins of a gate. */
  label: string;
  y: number;
  /** Operand beside the pin. */
  text: string;
  /** The operand as it is drawn, for example with its address. */
  shown: string;
  negated: boolean;
  open: boolean;
}

export interface Placed {
  id: number;
  shape: Shape;
  x: number;
  y: number;
  width: number;
  height: number;
  /** In the middle of the box, for example `&` or `MOVE`. */
  title: string;
  /** Above the box: instance or the operand of a coil. */
  above: { text: string; shown: string }[];
  /** Below the title: data types. */
  note: string;
  left: Pin[];
  right: Pin[];
  part: MirrorPart | null;
}

export interface Wire {
  points: [number, number][];
  /** The output that it begins at; 0 is the power rail. */
  from: number;
  out: string;
}

export interface Layout {
  boxes: Placed[];
  wires: Wire[];
  width: number;
  height: number;
}

const ROW = 18;
/** With room for a value below each operand. */
const LIVE_ROW = 27;
const HEAD = 22;
const CHAR = 6.7;
const GAP = 34;
const STUB = 14;
const LINE = 15;

/** Width of a text in the font of the editor. */
export const textWidth = (text: string) => Math.ceil(text.length * CHAR);

const GATES: Record<string, string> = { A: "&", O: ">=1", X: "X" };
const SIGNS: Record<string, string> = { Eq: "==", Ne: "<>", Gt: ">", Ge: ">=", Lt: "<", Le: "<=" };
/** Boxes of FBD with one bit above them, as TIA Portal labels them. */
const ASSIGN: Record<string, string> = {
  Coil: "=",
  SCoil: "S",
  RCoil: "R",
  NegCoil: "/=",
  Sr: "SR",
  Rs: "RS",
  PBox: "P_TRIG",
  NBox: "N_TRIG",
  PContact: "P",
  NContact: "N",
  PCoil: "P=",
  NCoil: "N=",
  Sd: "SD",
  Se: "SE",
  Sf: "SF",
  Sp: "SP",
  Ss: "SS",
  Jump: "JMP",
  JumpNot: "JMPN",
  Return: "RET",
  TrCoil: "TC",
  SvCoil: "SC",
  IlCoil: "IC",
};
const NAMES: Record<string, string> = {
  Move: "MOVE",
  Add: "ADD",
  Sub: "SUB",
  Mul: "MUL",
  Div: "DIV",
  Mod: "MOD",
  Neg: "NEG",
  Abs: "ABS",
  And: "AND",
  Or: "OR",
  Xor: "XOR",
  Convert: "CONV",
  Round: "ROUND",
  Not: "NOT",
  Rr: "ROR",
  Rl: "ROL",
};
/** Pins that say where the operand above the box belongs. */
const ABOVE = ["operand", "bit"];
const POWER_IN = ["en", "pre", "in"];

const number = (name: string) => Number(name.match(/\d+$/)?.[0] ?? 0);

/** In the order of TIA Portal: power first, then as declared or by number. */
function sortPins(names: string[], part: MirrorPart): string[] {
  const declared = new Map((part.pins ?? []).map(([name], i) => [name, i]));
  const rank = (name: string) => {
    const lower = name.toLowerCase();
    if (lower === "en" || lower === "pre" || lower === "eno") return -1;
    return declared.get(name) ?? 1000 + number(name);
  };
  return [...names].sort((a, b) => rank(a) - rank(b));
}

export interface Ends {
  ins: Set<string>;
  outs: Set<string>;
}

type Show = (text: string) => string;

function pinsOf(part: MirrorPart, ends: Ends, ladder: boolean, show: Show): Pick<Placed, "left" | "right" | "above"> {
  const reads = part.reads ?? {};
  const writes = part.writes ?? {};
  const gate = part.name in GATES;
  const lone = part.name in ASSIGN || gate || (ladder && isContact(part, ladder));
  const above: string[] = [];
  if (part.instance) above.push(part.instance);
  for (const name of ABOVE) if (reads[name] !== undefined) above.push(reads[name]!);
  for (const name of ABOVE) for (const text of writes[name] ?? []) above.push(text);

  const ins = new Set([...ends.ins, ...Object.keys(reads)].filter((n) => !ABOVE.includes(n)));
  const outs = new Set([...ends.outs, ...Object.keys(writes)].filter((n) => !ABOVE.includes(n)));
  if (gate && part.card) for (let i = 1; i <= part.card; i++) ins.add(`in${i}`);
  // Pins of a call are there also without anything connected.
  for (const [name, section] of part.pins ?? []) {
    if (outs.has(name) || ins.has(name)) continue;
    (section === "Output" || section === "Return" ? outs : ins).add(name);
  }
  for (const name of part.open ?? []) {
    if (!outs.has(name) && !ins.has(name) && !ABOVE.includes(name)) (/^(out|eno|q|et$|cv$|ret_val)/i.test(name) || ["Output", "Return"].includes(part.pins?.find(([n]) => n === name)?.[1] ?? "") ? outs : ins).add(name);
  }
  if (part.call || (!lone && ends.outs.has("eno"))) {
    if (part.call) ins.add("en");
    outs.add("eno");
  }
  const label = (name: string) => {
    if (gate || name === "pre") return "";
    if (lone && /^(in|out|q)$/i.test(name)) return "";
    if (/^(en|eno)$/i.test(name)) return name.toUpperCase();
    return part.call ? name : name.toUpperCase();
  };
  const pin = (name: string, texts: string[]): Pin => ({
    name,
    label: label(name),
    y: 0,
    text: texts.join(", "),
    shown: show(texts.join(", ")),
    negated: part.negated?.includes(name) ?? false,
    open: false,
  });
  const left = sortPins([...ins], part).map((n) => pin(n, reads[n] === undefined ? [] : [reads[n]!]));
  const right = sortPins([...outs], part).map((n) => pin(n, writes[n] ?? []));
  return { left, right, above: above.map((text) => ({ text, shown: show(text) })) };
}

const isContact = (part: MirrorPart, ladder: boolean) => ladder && ["Contact", "PContact", "NContact", "Not"].includes(part.name);
const isCoil = (part: MirrorPart, ladder: boolean) =>
  ladder && ["Coil", "SCoil", "RCoil", "NegCoil", "PCoil", "NCoil", "Jump", "JumpNot", "Return", "TrCoil", "SvCoil", "IlCoil"].includes(part.name);

function measure(part: MirrorPart, ends: Ends, ladder: boolean, show: Show, row: number): Placed {
  const { left, right, above } = pinsOf(part, ends, ladder, show);
  const base = { id: part.id, x: 0, y: 0, above, left, right, part, note: "" };
  if (isContact(part, ladder) || isCoil(part, ladder)) {
    for (const p of [...left, ...right]) {
      p.y = 12;
      p.label = "";
    }
    const mark = { PContact: "P", NContact: "N", Not: "NOT", SCoil: "S", RCoil: "R", PCoil: "P", NCoil: "N", Jump: "JMP", JumpNot: "JMPN", Return: "RET", TrCoil: "TC", SvCoil: "SC", IlCoil: "IC" }[part.name] ?? "";
    const shape = isCoil(part, ladder) ? "coil" : "contact";
    return { ...base, shape, width: 30, height: 24, title: part.negated?.includes("operand") ? "/" : mark };
  }
  const title = part.call ? part.name : (GATES[part.name] ?? SIGNS[part.name] ?? ASSIGN[part.name] ?? NAMES[part.name] ?? part.name);
  const types = (part.choices ?? []).filter(([name]) => !/^card$/i.test(name)).map(([, value]) => value);
  const note = types.join(" to ");
  // A gate has its sign in the first line; other boxes need a line for the name.
  const slim = part.name in GATES || part.name in ASSIGN;
  const head = slim ? 6 : HEAD + (note ? 12 : 0);
  const rows = Math.max(left.length, right.length, 1);
  left.forEach((p, i) => (p.y = head + i * row + ROW / 2));
  right.forEach((p, i) => (p.y = head + (rows - right.length + i) * row + ROW / 2));
  // The result of a gate leaves at the bottom, as in TIA Portal; ENO of a box as well.
  const widest = (pins: Pin[]) => Math.max(0, ...pins.map((p) => textWidth(p.label)));
  const width = Math.max(slim ? 44 : 64, textWidth(title) + 18, textWidth(note) + 14, widest(left) + widest(right) + 26);
  return { ...base, shape: "box", title, note, width, height: head + rows * row + 4 };
}

/** Texts beside a box need room in its column. */
const beside = (pins: Pin[]) => Math.max(0, ...pins.map((p) => (p.shown ? textWidth(p.shown) + STUB + 6 : 0)));

export function layoutGraph(graph: MirrorGraph, ladder = false, show: Show = (text) => text, live = false): Layout {
  const row = live ? LIVE_ROW : ROW;
  const ends = new Map<number, Ends>();
  const of = (id: number) => {
    if (!ends.has(id)) ends.set(id, { ins: new Set(), outs: new Set() });
    return ends.get(id)!;
  };
  for (const [from, out, to, into] of graph.wires) {
    of(from).outs.add(out);
    of(to).ins.add(into);
  }
  const boxes = new Map<number, Placed>();
  for (const part of graph.parts) boxes.set(part.id, measure(part, of(part.id), ladder, show, row));
  const wires = graph.wires.filter(([from, , to]) => (from === 0 || boxes.has(from)) && boxes.has(to));

  // Column: one more than the longest way from the left. A loop ends the search.
  const feeds = new Map<number, [number, string, string][]>();
  for (const [from, out, to, into] of wires) {
    if (from === 0) continue;
    feeds.set(to, [...(feeds.get(to) ?? []), [from, out, into]]);
  }
  const column = new Map<number, number>();
  const visiting = new Set<number>();
  const rank = (id: number): number => {
    const known = column.get(id);
    if (known !== undefined) return known;
    if (visiting.has(id)) return 0;
    visiting.add(id);
    const own = Math.max(-1, ...(feeds.get(id) ?? []).map(([from]) => rank(from))) + 1;
    visiting.delete(id);
    column.set(id, own);
    return own;
  };
  for (const id of boxes.keys()) rank(id);

  // Rows: from the ends of the network back to what feeds them.
  const free: number[] = [];
  const done = new Set<number>();
  const pinY = (box: Placed, side: "left" | "right", name: string) => box[side].find((p) => p.name === name)?.y ?? HEAD;
  const aboveOf = (box: Placed) => box.above.length * LINE + 4;
  const place = (id: number, wanted: number) => {
    if (done.has(id)) return;
    done.add(id);
    const box = boxes.get(id)!;
    const at = column.get(id)!;
    let top = Math.max(wanted, (free[at] ?? 0) + aboveOf(box));
    const sources = [...(feeds.get(id) ?? [])].sort((a, b) => pinY(box, "left", a[2]) - pinY(box, "left", b[2]));
    let first = true;
    for (const [from, out, into] of sources) {
      if (done.has(from)) continue;
      const source = boxes.get(from)!;
      place(from, top + pinY(box, "left", into) - pinY(source, "right", out));
      // The first input is level with its source, so the box moves down with it.
      if (first) top = Math.max(top, source.y + pinY(source, "right", out) - pinY(box, "left", into));
      first = false;
    }
    box.y = top;
    free[at] = Math.max(free[at] ?? 0, top + box.height + 10);
  };
  const used = new Set(wires.map(([from]) => from));
  let next = 0;
  const lowest = () => Math.max(0, ...[...done].map((id) => boxes.get(id)!.y + boxes.get(id)!.height));
  for (const box of boxes.values()) {
    if (used.has(box.id)) continue;
    // Several results of one signal stand below each other.
    const joined = (feeds.get(box.id) ?? []).some(([from]) => done.has(from));
    place(box.id, joined ? 0 : next);
    next = lowest() + 12;
  }
  for (const box of boxes.values()) place(box.id, next);

  // Columns get the width of their widest box and of the texts beside it.
  const count = Math.max(0, ...column.values()) + 1;
  const all = [...boxes.values()];
  let x = ladder ? 20 : 8;
  /** Where the vertical wires in front of a column stand: left of the texts there. */
  const lane0: number[] = [];
  for (let i = 0; i < count; i++) {
    const own = all.filter((b) => column.get(b.id) === i);
    const room = Math.max(0, ...own.map((b) => beside(b.left)));
    const over = Math.max(0, ...own.flatMap((b) => b.above.map((t) => (textWidth(t.shown) - b.width) / 2)));
    if (i) x += GAP;
    lane0[i] = x - 6;
    x += Math.max(room, over);
    const width = Math.max(0, ...own.map((b) => b.width));
    for (const b of own) b.x = x;
    const after = Math.max(0, ...own.map((b) => b.width - width + beside(b.right)));
    x += width + Math.max(after, over);
  }

  const lines: Wire[] = [];
  const rail: number[] = [];
  const lanes = new Map<string, number>();
  for (const [from, out, to, into] of wires) {
    const b = boxes.get(to)!;
    const end: [number, number] = [b.x, b.y + pinY(b, "left", into)];
    if (from === 0) {
      rail.push(end[1]);
      lines.push({ points: [[8, end[1]], end], from: 0, out: "" });
      continue;
    }
    const a = boxes.get(from)!;
    const start: [number, number] = [a.x + a.width, a.y + pinY(a, "right", out)];
    // One lane for each output, so that two signals do not run into one.
    const gap = `${column.get(to)}`;
    const key = `${gap}:${from}:${out}`;
    if (!lanes.has(key)) lanes.set(key, [...lanes.keys()].filter((k) => k.startsWith(`${gap}:`)).length);
    const middle = Math.max(start[0] + 4, lane0[column.get(to)!]! - ((lanes.get(key)! * 6) % 24));
    lines.push({
      points: start[1] === end[1] ? [start, end] : [start, [middle, start[1]], [middle, end[1]], end],
      from,
      out,
    });
  }
  const height = Math.max(0, ...all.map((b) => b.y + b.height)) + 10;
  if (rail.length) lines.push({ points: [[8, 0], [8, height]], from: 0, out: "" });
  return { boxes: all, wires: lines, width: Math.ceil(x) + 12, height };
}
