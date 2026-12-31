/** The boxes, contacts and coils of LAD and FBD: their sizes, names, pins and texts. */
import { ABOVE } from "../model/edit";
import { COMPARES, isCoil, isContact, known, needed, pinsOf, pinType, powerIn, powerOut } from "../model/instructions";
import type { MirrorPart } from "../../../shared/types/mirror";

export type Shape = "box" | "contact" | "coil" | "compare";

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
  /** Nothing is there yet: `!` when it has to be written, `?` when it can stay empty. */
  hole: "" | "!" | "?";
}

/** An operand over or under a symbol. */
export interface Label {
  pin: string;
  text: string;
  shown: string;
  hole: Pin["hole"];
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
  above: Label[];
  /** The second value of a comparison. */
  below?: Label;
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
  /** Other outputs whose current comes together in this line. */
  also?: [part: number, pin: string][];
  /** The input that it leads to, where there is one. */
  to?: number;
  into?: string;
  /** The elements of the branch that this line belongs to. */
  branch?: number[];
}

export interface Layout {
  boxes: Placed[];
  wires: Wire[];
  width: number;
  height: number;
}

export const ROW = 18;
/** With a value above each operand, and a gap that keeps it apart from the operand before. */
export const LIVE_ROW = 34;
export const HEAD = 22;
const CHAR = 6.7;
export const STUB = 14;
export const LINE = 15;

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
const number = (name: string) => Number(name.match(/\d+$/)?.[0] ?? 0);

/** In the order of TIA Portal: power first, then as the instruction or the block has them. */
function sortPins(names: string[], part: MirrorPart, own: string[], first: string): string[] {
  const rank = (name: string) => {
    if (name === first || /^(en|pre|eno)$/i.test(name)) return -1;
    const at = own.findIndex((n) => n.toLowerCase() === name.toLowerCase());
    return at < 0 ? 1000 + number(name) : at;
  };
  return [...names].sort((a, b) => rank(a) - rank(b));
}

export interface Ends {
  ins: Set<string>;
  outs: Set<string>;
}

export type Show = (text: string) => string;

/** What TIA Portal writes where an operand is missing. */
export const holeText = (part: MirrorPart, pin: string, hole: Pin["hole"]) =>
  hole === "?" ? "..." : pin !== "instance" && pinType(part, pin) === "Bool" ? "<??.?>" : hole ? "<???>" : "";

function pinsAt(part: MirrorPart, ends: Ends, ladder: boolean, show: Show): Pick<Placed, "left" | "right" | "above" | "below"> {
  const reads = part.reads ?? {};
  const writes = part.writes ?? {};
  const gate = part.name in GATES && !part.call;
  const lone = !part.call && (part.name in ASSIGN || gate || (ladder && isContact(part)));
  const own = pinsOf(part);
  const hole = (pin: string, text: string): Pin["hole"] => (text || ends.ins.has(pin) || ends.outs.has(pin) ? "" : needed(part, pin) ? "!" : "?");
  const label = (pin: string, text: string): Label => {
    const h = hole(pin, text);
    return { pin, text, shown: text ? show(text) : holeText(part, pin, h), hole: h };
  };
  const above: Label[] = [];
  if (part.instance || part.call === "FB" || known(part)?.instance) above.push(part.instance ? label("instance", part.instance) : { pin: "instance", text: "", shown: "<???>", hole: "!" });
  for (const name of ABOVE) {
    if (reads[name] !== undefined) above.push(label(name, reads[name]!));
    else if (writes[name]?.length) above.push(...writes[name]!.map((text) => label(name, text)));
    else if (own.ins.includes(name)) above.push(label(name, ""));
  }

  const same = (list: Iterable<string>, name: string) => [...list].some((n) => n.toLowerCase() === name.toLowerCase());
  const ins = new Set([...ends.ins, ...Object.keys(reads)].filter((n) => !ABOVE.includes(n)));
  const outs = new Set([...ends.outs, ...Object.keys(writes)].filter((n) => !ABOVE.includes(n)));
  if (gate && part.card) for (let i = 1; i <= part.card; i++) ins.add(`in${i}`);
  // Pins are there also without anything connected.
  for (const name of own.ins) if (!ABOVE.includes(name) && !same(ins, name) && (ladder || name !== "pre")) ins.add(name);
  for (const name of own.outs) if (!same(outs, name)) outs.add(name);
  for (const name of part.open ?? []) {
    if (!same(outs, name) && !same(ins, name) && !ABOVE.includes(name)) (/^(out|eno|q|et$|cv$|ret_val)/i.test(name) ? outs : ins).add(name);
  }
  const title = (name: string) => {
    if (gate || name === "pre") return "";
    if (lone && /^(in|out|q)$/i.test(name)) return "";
    if (COMPARES.includes(part.name) && name === "out") return "";
    if (/^(en|eno)$/i.test(name)) return name.toUpperCase();
    return part.call ? name : name.toUpperCase();
  };
  const pin = (name: string, texts: string[]): Pin => {
    const text = texts.join(", ");
    const h = hole(name, text);
    const power = name === powerIn(part) || name === powerOut(part) || /^(en|eno|pre)$/i.test(name);
    return { name, label: title(name), y: 0, text, shown: text ? show(text) : h && !power ? holeText(part, name, h) : "", negated: part.negated?.includes(name) ?? false, hole: power ? "" : h };
  };
  const left = sortPins([...ins], part, own.ins, powerIn(part, [...ins])).map((n) => pin(n, reads[n] === undefined ? [] : [reads[n]!]));
  const right = sortPins([...outs], part, own.outs, ladder ? powerOut(part) : "").map((n) => pin(n, writes[n] ?? []));
  return { left, right, above };
}

const MARKS: Record<string, string> = { PContact: "P", NContact: "N", Not: "NOT", NegCoil: "/", SCoil: "S", RCoil: "R", PCoil: "P", NCoil: "N", Jump: "JMP", JumpNot: "JMPN", Return: "RET", TrCoil: "TC", SvCoil: "SC", IlCoil: "IC" };

export const titleOf = (part: MirrorPart) =>
  part.call ? part.name : (GATES[part.name] ?? SIGNS[part.name] ?? ASSIGN[part.name] ?? NAMES[part.name] ?? known(part)?.title ?? part.name);

export function measure(part: MirrorPart, ends: Ends, ladder: boolean, show: Show, row: number): Placed {
  const { left, right, above } = pinsAt(part, ends, ladder, show);
  const base = { id: part.id, x: 0, y: 0, above, left, right, part, note: "" };
  if (ladder && (isContact(part) || isCoil(part))) {
    for (const p of [...left, ...right]) {
      p.y = 12;
      p.label = "";
    }
    // The label of a jump stands where the others have their operand.
    const jump = left.find((p) => p.name === "label");
    const tops = jump ? [{ pin: "label", text: jump.text, shown: jump.shown, hole: jump.hole }] : above;
    return { ...base, above: tops, left: left.filter((p) => p !== jump), shape: isCoil(part) ? "coil" : "contact", width: 30, height: 24, title: part.negated?.includes("operand") ? "/" : (MARKS[part.name] ?? "") };
  }
  const types = (part.choices ?? []).filter(([name]) => !/^card$/i.test(name)).map(([, value]) => value);
  const note = types.join(" to ");
  if (ladder && !part.call && part.name in SIGNS) {
    const [one, two] = ["in1", "in2"].map((n) => left.find((p) => p.name === n)) as [Pin | undefined, Pin | undefined];
    if (one && two && !ends.ins.has("in1") && !ends.ins.has("in2")) {
      const as = (p: Pin): Label => ({ pin: p.name, text: p.text, shown: p.shown, hole: p.hole });
      for (const p of [...left, ...right]) p.y = 12;
      return { ...base, above: [as(one)], below: as(two), left: left.filter((p) => p !== one && p !== two), shape: "compare", width: 48, height: 24, title: SIGNS[part.name]!, note };
    }
  }
  const title = titleOf(part);
  // A gate has its sign in the first line; other boxes need a line for the name.
  const slim = !part.call && (part.name in GATES || part.name in ASSIGN);
  const head = slim ? 6 : HEAD + (note ? 12 : 0);
  const rows = Math.max(left.length, right.length, 1);
  left.forEach((p, i) => (p.y = head + i * row + ROW / 2));
  // The result of a gate leaves at the bottom, as in TIA Portal; on a rung the current goes straight on.
  right.forEach((p, i) => (p.y = head + (ladder ? i : rows - right.length + i) * row + ROW / 2));
  const widest = (pins: Pin[]) => Math.max(0, ...pins.map((p) => textWidth(p.label)));
  const width = Math.max(slim ? 44 : 64, textWidth(title) + 18, textWidth(note) + 14, widest(left) + widest(right) + 26);
  return { ...base, shape: "box", title, note, width, height: head + rows * row + 4 };
}

/** Room for the texts beside a box. */
export const beside = (pins: Pin[]) => Math.max(0, ...pins.map((p) => (p.shown ? textWidth(p.shown) + STUB + 6 : 0)));
