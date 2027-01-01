/**
 * What happens in the LAD and FBD networks of the open page: what is chosen, where the next instruction
 * goes, which operand is written. The networks only draw and tell where they were clicked.
 */
import type { MenuRequest } from "../../../shared/components/menu";
import { t } from "../../../shared/i18n/index.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import * as fbd from "../ladfbd/fbdEdit";
import * as lad from "../ladfbd/ladEdit";
import type { Spot } from "../ladfbd/ladEdit";
import { homeOf, isCondition, parse } from "../ladfbd/ladTree";
import { ABOVE, addPart, connect, cut, exchange, isOutput, negate, newPart, openPins, operandOf, resize, setChoice, setInstance, setOperand } from "../model/edit";
import { INSTRUCTIONS, isCoil, isContact, isGate, known, pinsOf, pinType, type Instruction } from "../model/instructions";
import { offers, qualify, typeOf, type Offer, type Scope } from "../model/operands";

/** A network on the page: of the block itself, or a condition of its sequence. */
export interface Sheet {
  key: string;
  graph: () => MirrorGraph;
  ladder: () => boolean;
  change: (graph: MirrorGraph, kind?: string) => void;
  /** Where a pin is in the window. */
  where: (part: number, pin: string) => { x: number; y: number } | null;
  focus: () => void;
}

export interface Entry {
  sheet: string;
  part: number;
  pin: string;
  text: string;
  x: number;
  y: number;
  /** The text was there before, so that all of it is marked. */
  whole: boolean;
}

/** Copied once, pasted in any network of any block. */
const clip = $state<{ now: { ladder: boolean; graph: MirrorGraph } | null }>({ now: null });

/** An element that is to be chosen as soon as its block is open for writing. */
export const wish = $state<{ now: { network: number; part: number } | null }>({ now: null });

/** What the list of instructions needs to know of the open block. */
export interface Card {
  desk: Desk;
  readonly ladder: boolean;
  /** The open block does not call itself. */
  own: string;
}
/** The block that is open for editing, for the menu bar. */
class OnTop {
  desk = $state.raw<Desk | null>(null);
  /** A table of tags is being written. */
  table = $state(false);
  /** Only while its networks take instructions. */
  card = $state.raw<Card | null>(null);
  /** Adds a network to the open block behind the chosen one; only while it can be written. */
  addNet = $state.raw<(() => void) | null>(null);
  /** Goes to the search field over the networks of the open block, when it has one. */
  seek = $state.raw<(() => void) | null>(null);
  /** Opens find and replace of the open text. */
  find = $state.raw<(() => void) | null>(null);
  /** Shows or hides the list; set by the window. */
  toggleCard: () => void = () => {};
  /** Brings Watch / Force to the front; set by the window. */
  showWatch: () => void = () => {};
}
export const onTop = new OnTop();

export class Desk {
  /** What the names of the page are, and a name for a new instance. */
  scope: () => Scope;
  /** Gives an instance to a timer, a counter or an FB. */
  instance: (part: MirrorPart, kind: string) => string | Promise<string>;

  private puts = 0;
  /** Just put in: the next instruction goes behind it instead of taking its place, until one clicks it. */
  fresh = 0;
  private sheets = new Map<string, Sheet>();
  active = $state("");
  ids = $state.raw<ReadonlySet<number>>(new Set());
  /** The place that the next instruction goes to, when no element is chosen. */
  cursor = $state.raw<Spot | null>(null);
  entry = $state.raw<Entry | null>(null);
  /** The empty box asks what it is. */
  picker = $state.raw<{ sheet: string; spot: Spot | null; x: number; y: number } | null>(null);
  menu = $state.raw<MenuRequest | null>(null);
  readonly canPaste = $derived(!!clip.now);

  constructor(scope: () => Scope, instance: (part: MirrorPart, kind: string) => string | Promise<string>) {
    this.scope = scope;
    this.instance = instance;
  }

  /** An action for the element of a network. */
  add(sheet: Sheet) {
    this.sheets.set(sheet.key, sheet);
    return () => {
      if (this.sheets.get(sheet.key) === sheet) this.sheets.delete(sheet.key);
    };
  }
  sheet(key = this.active): Sheet | null {
    return this.sheets.get(key) ?? null;
  }
  isChosen = (key: string, id: number) => this.active === key && this.ids.has(id);

  private no(why = t("Tutaj nie można tego wstawić.")) {
    plc.problem = why;
  }

  // -- choosing -------------------------------------------------------------------

  choose(key: string, ids: Iterable<number>, more = false) {
    const next = new Set(more && key === this.active ? this.ids : []);
    for (const id of ids) if (more && next.has(id)) next.delete(id);
      else next.add(id);
    this.active = key;
    this.ids = next;
    this.cursor = null;
    if (!next.has(this.fresh)) this.fresh = 0;
  }
  point(key: string, spot: Spot | null) {
    this.active = key;
    this.ids = new Set();
    this.cursor = spot;
  }
  chooseAll() {
    const sheet = this.sheet();
    if (sheet) this.choose(sheet.key, sheet.graph().parts.filter((p) => !lad.fixed(p) && p.name !== "O").map((p) => p.id));
  }
  /** The next element, for the arrow keys. */
  step(by: 1 | -1, more = false) {
    const sheet = this.sheet();
    if (!sheet) return;
    const all = sheet.ladder() ? lad.order(sheet.graph()) : sheet.graph().parts.map((p) => p.id);
    const last = [...this.ids].at(-1) ?? (this.cursor?.id || null);
    const at = last === null ? (by > 0 ? -1 : all.length) : all.indexOf(last);
    const next = all[at + by];
    if (next !== undefined) this.choose(sheet.key, [next], more);
  }
  private get lone(): MirrorPart | null {
    const [id, other] = this.ids;
    return id === undefined || other !== undefined ? null : (this.sheet()?.graph().parts.find((p) => p.id === id) ?? null);
  }

  // -- putting in ------------------------------------------------------------------

  /** Takes a new graph, chooses what is new and asks for its first operand. */
  private async done(sheet: Sheet, graph: MirrorGraph | null, fresh: number[], ask: boolean): Promise<boolean> {
    if (!graph) {
      this.no();
      return false;
    }
    let next = graph;
    // The instance and the box are one step back.
    const kind = `put${++this.puts}`;
    for (const id of fresh) {
      const part = next.parts.find((p) => p.id === id);
      if (!part || part.instance || !(part.call === "FB" || known(part)?.instance)) continue;
      // The place of the instance can be a new data block, and that takes a moment.
      const name = await this.instance(part, kind);
      if (name) next = setInstance(next, id, name);
    }
    sheet.change(next, kind);
    this.choose(sheet.key, fresh);
    // Until the field is there, the keys belong to the network and not to the button that was clicked.
    sheet.focus();
    if (ask) this.ask(sheet.key, fresh);
    return true;
  }

  /** Where something goes when nothing says it: behind what is chosen, or at the end. */
  private spotFor(sheet: Sheet): Spot {
    const graph = sheet.graph();
    if (this.cursor) return this.cursor;
    const id = [...this.ids].at(-1);
    if (sheet.ladder()) {
      const part = graph.parts.find((p) => p.id === id);
      if (part) return isCoil(part) ? { at: "before", id: part.id } : { at: "after", id: part.id };
      const all = lad.order(graph);
      const open = lad.unfinished(graph).at(-1);
      if (open !== undefined) return { at: "after", id: open };
      const end = graph.parts.find((p) => p.id === all.at(-1));
      // The coil of a condition is there first, and contacts go in front of it.
      if (end && isCondition(end)) return { at: "before", id: end.id };
      return { at: "rung", id: all.at(-1) ?? 0 };
    }
    const part = graph.parts.find((p) => p.id === id);
    if (part) return isCoil(part) ? { at: "input", id: part.id, pin: "in" } : { at: "output", id: part.id, pin: pinsOf(part).outs.find((o) => pinType(part, o) === "Bool") ?? "out" };
    const end = graph.parts.find(isCondition);
    return end ? { at: "input", id: end.id, pin: "in" } : { at: "free", id: 0 };
  }

  /** A click in the lists of instructions: another one of its kind takes the place of the chosen element. */
  async pick(what: Instruction): Promise<boolean> {
    const [sheet, part] = [this.sheet(), this.lone];
    const now = part && { name: part.name, negated: part.name === "Contact" && !!part.negated?.includes("operand") };
    const kin = sheet && part ? this.kinOf(part, sheet.ladder()) : [];
    const other = now && (now.name !== what.name || now.negated !== !!what.negated);
    if (sheet && part && other && part.id !== this.fresh && kin.some((k) => k.name === what.name && !!k.negated === !!what.negated)) {
      this.become(sheet.key, part.id, what);
      return true;
    }
    const good = await this.insert(what);
    if (good) this.fresh = this.lone?.id ?? 0;
    return good;
  }

  insert(what: Instruction, at?: Spot | null, key = this.active, ask = true): Promise<boolean> {
    const sheet = this.sheet(key);
    if (!sheet) {
      this.no(t("Kliknij najpierw network, w którym ma stanąć instrukcja."));
      return Promise.resolve(false);
    }
    const graph = sheet.graph();
    return this.put(sheet, newPart(graph, translated(what, sheet.ladder())), at, ask);
  }

  put(sheet: Sheet, part: MirrorPart, at?: Spot | null, ask = true): Promise<boolean> {
    const graph = sheet.graph();
    if (sheet.ladder()) {
      if (!parse(graph)) return Promise.resolve((this.no(t("Ta sieć nie jest zwykłą drabinką. Przełącz ją na FBD, aby ją zmienić.")), false));
      const near = [...this.ids].at(-1);
      // A coil looks for the end of its rung by itself.
      if (isCoil(part) && !at && !this.cursor) return this.done(sheet, lad.addCoil(graph, near ?? 0, part), [part.id], ask);
      let next = lad.insert(graph, at ?? this.spotFor(sheet), [part]);
      if (!next && !at && !this.cursor && this.ids.size) next = lad.insert(graph, { at: "rung", id: near! }, [part]);
      return this.done(sheet, next, [part.id], ask);
    }
    const chosen = this.lone;
    if (isCoil(part) && !at && chosen && !this.cursor) return this.done(sheet, fbd.sorted(fbd.addCoil(graph, chosen.id, part)), [part.id], ask);
    const next = fbd.insert(graph, at ?? this.spotFor(sheet), part) ?? (at ? null : addPart(graph, part));
    return this.done(sheet, next && fbd.sorted(next), [part.id], ask);
  }

  /** A contact in parallel with what is chosen; in FBD an OR with one more input. */
  parallel() {
    const sheet = this.sheet();
    if (!sheet || !this.ids.size) return this.no(t("Zaznacz styk, do którego ma powstać gałąź równoległa."));
    const graph = sheet.graph();
    if (!sheet.ladder()) return this.insert(INSTRUCTIONS().find((i) => i.name === "O")!);
    const part = newPart(graph, INSTRUCTIONS().find((i) => i.name === "Contact")!);
    return this.done(sheet, lad.parallel(graph, this.ids, [part]), [part.id], true);
  }

  /** The next instruction begins a branch under what is chosen. */
  openBranch() {
    const sheet = this.sheet();
    if (!sheet) return this.no(t("Zaznacz miejsce, w którym ma się zacząć gałąź."));
    const rungs = sheet.ladder() ? parse(sheet.graph()) : null;
    if (!rungs) return this.no(t("Gałąź otwiera się w LAD. W FBD połącz wyjście z kolejnym wejściem."));
    const id = [...this.ids][0] ?? this.cursor?.id ?? 0;
    const home = id ? homeOf(rungs, id) : null;
    if (!home) return this.point(sheet.key, { at: "rung", id: rungs.at(-1)?.items[0]?.id ?? 0 });
    if (home.par) return this.point(sheet.key, { at: "under", id });
    const behind = this.cursor?.at === "after";
    const before = behind ? home.list[home.at] : home.list[home.at - 1];
    if (before) return this.point(sheet.key, { at: "branch", id: before.id });
    // At the beginning of a way: beside it, from the same point.
    const up = home.siblings && home.siblings !== rungs ? parentOf(rungs, home.list[0]!.id) : 0;
    this.point(sheet.key, up ? { at: "branch", id: up } : { at: "rung", id });
  }

  /** Joins the branch with the line above it, behind `to` or as far as contacts go. */
  closeBranch(id = [...this.ids].at(-1) ?? 0, to?: number, key = this.active) {
    const sheet = this.sheet(key);
    if (!sheet?.ladder() || !id) return this.no(t("Zaznacz ostatni styk otwartej gałęzi."));
    const next = lad.join(sheet.graph(), id, to);
    if (!next) return this.no(t("Tej gałęzi nie można tu zamknąć."));
    sheet.change(next);
    this.choose(sheet.key, [id]);
  }

  // -- taking away, copying, moving ----------------------------------------------------

  remove() {
    const sheet = this.sheet();
    if (!sheet) return;
    const graph = sheet.graph();
    if (this.cursor?.at === "input") {
      const { id, pin } = this.cursor;
      const part = graph.parts.find((p) => p.id === id);
      if (!part) return;
      if (graph.wires.some(([, , to, into]) => to === id && into === pin)) return sheet.change(cut(graph, id, pin));
      if (operandOf(part, pin)) return sheet.change(setOperand(graph, id, pin, ""));
      return sheet.change(resize(graph, id, -1, pin));
    }
    const gone = [...this.ids].filter((id) => !graph.parts.some((p) => p.id === id && lad.fixed(p)));
    if (!gone.length) return;
    const all = sheet.ladder() ? lad.order(graph) : graph.parts.map((p) => p.id);
    const next = sheet.ladder() ? lad.remove(graph, gone) : fbd.remove(graph, gone);
    if (!next) return this.no(t("Ta sieć nie jest zwykłą drabinką. Przełącz ją na FBD, aby ją zmienić."));
    sheet.change(next);
    const left = all.slice(0, all.indexOf(gone[0]!)).filter((id) => !gone.includes(id)).at(-1) ?? all.find((id) => !gone.includes(id));
    this.choose(sheet.key, left === undefined ? [] : [left]);
    sheet.focus();
  }

  copy(): boolean {
    const sheet = this.sheet();
    const ids = new Set([...this.ids].filter((id) => !sheet?.graph().parts.some((p) => p.id === id && lad.fixed(p))));
    if (!sheet || !ids.size) return false;
    const graph = sheet.ladder() ? lad.pick(sheet.graph(), ids) : fbd.pick(sheet.graph(), ids);
    if (!graph) return false;
    clip.now = { ladder: sheet.ladder(), graph: $state.snapshot(graph) as MirrorGraph };
    return true;
  }
  cutOut() {
    if (this.copy()) this.remove();
  }
  async paste(at?: Spot | null) {
    const sheet = this.sheet();
    const what = clip.now && ($state.snapshot(clip.now) as { ladder: boolean; graph: MirrorGraph });
    if (!sheet || !what) return;
    if (what.ladder !== sheet.ladder()) return this.no(t("Skopiowane elementy są z innego języka. Przełącz język sieci."));
    // Two timers must not share one instance.
    const graph = { ...what.graph, parts: what.graph.parts.map((p) => (known(p)?.instance || p.call === "FB" ? { ...p, instance: undefined } : p)) };
    const spot = at ?? this.spotFor(sheet);
    const done = sheet.ladder() ? lad.paste(sheet.graph(), spot, graph) : fbd.paste(sheet.graph(), spot, graph);
    await this.done(sheet, done?.graph ?? null, done?.ids ?? [], false);
  }
  async duplicate() {
    const kept = clip.now;
    if (this.copy()) await this.paste();
    clip.now = kept;
  }

  /** From one place to another, also between networks. */
  async move(from: string, ids: ReadonlySet<number>, to: Sheet, spot: Spot, copy: boolean) {
    const source = this.sheet(from);
    if (!source) return;
    if (from === to.key && !copy) {
      const next = to.ladder() ? lad.move(to.graph(), ids, spot) : fbd.move(to.graph(), ids, spot);
      if (!next) return this.no(t("Tutaj nie można tego przenieść."));
      to.change(next);
      return this.choose(to.key, ids);
    }
    if (source.ladder() !== to.ladder()) return this.no(t("Skopiowane elementy są z innego języka. Przełącz język sieci."));
    const kept = clip.now;
    this.choose(from, ids);
    this.copy();
    if (!copy) {
      // Its instance goes along: nothing else uses it any more.
      const graph = clip.now!.graph;
      const done = to.ladder() ? lad.paste(to.graph(), spot, graph) : fbd.paste(to.graph(), spot, graph);
      if (!done) this.no();
      else {
        this.remove();
        to.change(done.graph);
        this.choose(to.key, done.ids);
      }
    } else {
      this.active = to.key;
      await this.paste(spot);
    }
    clip.now = kept;
  }

  /** A line from an output to an input. */
  wire(key: string, from: number, pin: string, to: number, into: string) {
    const sheet = this.sheet(key);
    if (!sheet || !fbd.fits(sheet.graph(), from, pin, to, into)) return this.no(t("Tych dwóch miejsc nie można połączyć."));
    sheet.change(fbd.sorted(connect(sheet.graph(), from, pin, to, into)));
  }

  // -- the chosen element --------------------------------------------------------------

  /** Instructions that can take its place. */
  kinOf(part: MirrorPart, ladder: boolean): Instruction[] {
    const kin = known(part)?.kin;
    if (!kin) return [];
    return INSTRUCTIONS().filter((i) => i.kin === kin && (!i.only || i.only === (ladder ? "LAD" : "FBD")));
  }
  become(key: string, id: number, what: Instruction) {
    const sheet = this.sheet(key);
    sheet?.change(exchange(sheet.graph(), id, what));
  }
  choice(key: string, id: number, name: string, value: string) {
    const sheet = this.sheet(key);
    sheet?.change(setChoice(sheet.graph(), id, name, value));
  }
  negate(key: string, id: number, pin: string) {
    const sheet = this.sheet(key);
    sheet?.change(negate(sheet.graph(), id, pin));
  }
  /** Turns the result round: another contact in LAD, a circle in FBD. */
  invert() {
    const sheet = this.sheet();
    if (!sheet) return;
    if (this.cursor?.at === "input") return this.negate(sheet.key, this.cursor.id, this.cursor.pin);
    const part = this.lone;
    if (part && sheet.ladder() && part.name === "Contact") this.negate(sheet.key, part.id, "operand");
    else if (part && isGate(part)) this.negate(sheet.key, part.id, "out");
  }
  grow(key: string, id: number) {
    const sheet = this.sheet(key);
    const more = sheet && fbd.addInput(sheet.graph(), id);
    if (!sheet || !more) return;
    sheet.change(more.graph);
    this.write(key, id, more.pin);
  }

  // -- operands ----------------------------------------------------------------------

  /** Opens the field of an operand. `typed` is the key that it was opened with. */
  write(key: string, part: number, pin: string, typed?: string) {
    const sheet = this.sheet(key);
    if (!sheet) return;
    // The place is known after the network has been drawn.
    requestAnimationFrame(() => {
      const of = sheet.graph().parts.find((p) => p.id === part);
      const at = sheet.where(part, pin);
      if (!of || !at) return;
      const text = pin === "instance" ? (of.instance ?? "") : operandOf(of, pin);
      this.active = key;
      this.ids = new Set([part]);
      this.cursor = null;
      this.entry = { sheet: key, part, pin, text: typed ?? text, ...at, whole: typed === undefined };
    });
  }
  /** The first operand of an element, for Enter and for typing. */
  writeFirst(typed?: string) {
    const part = this.lone;
    if (!part) return;
    const hole = openPins(this.sheet()!.graph()).find((h) => h.part === part.id);
    const { ins } = pinsOf(part);
    const pin = hole?.pin ?? ins.find((n) => ABOVE.includes(n)) ?? ins.find((n) => operandOf(part, n)) ?? (isCondition(part) ? "in" : ins[1]);
    if (pin) this.write(this.active, part.id, pin, typed);
  }
  private ask(key: string, fresh: number[]) {
    const sheet = this.sheet(key);
    const hole = sheet && openPins(sheet.graph()).find((h) => fresh.includes(h.part));
    if (hole) this.write(key, hole.part, hole.pin);
    else sheet?.focus();
  }

  offers(text: string): Offer[] {
    const { entry } = this;
    const part = entry && this.sheet(entry.sheet)?.graph().parts.find((p) => p.id === entry.part);
    if (!entry || !part || entry.pin === "label") return [];
    return offers(text, entry.pin === "instance" ? (part.call ? `"${part.name}"` : "") : pinType(part, entry.pin), this.scope());
  }

  /** Writes the text of the field. `then` leads on to the next empty place. */
  commit(text: string, then: "next" | "stay" | "back" = "next", entry = this.entry) {
    // The field of another operand may be open already: its text is not touched.
    const last = this.entry === entry;
    if (last) this.entry = null;
    const sheet = entry && this.sheet(entry.sheet);
    if (!entry || !sheet) return;
    const scope = this.scope();
    const graph = sheet.graph();
    const part = graph.parts.find((p) => p.id === entry.part);
    if (!part) return;
    const full = entry.pin === "label" ? text.trim() : text.split(",").map((one) => qualify(one, scope)).filter(Boolean).join(", ");
    let next = entry.pin === "instance" ? setInstance(graph, part.id, full) : full === operandOf(part, entry.pin) ? graph : setOperand(graph, part.id, entry.pin, full);
    // The first value says which type the box works with.
    const types = known(part)?.types;
    const type = typeOf(full, scope);
    if (next !== graph && types?.includes(type) && !/^(pt|n)$/i.test(entry.pin) && !ABOVE.slice(1).includes(entry.pin)) {
      const others = Object.entries({ ...part.reads, ...part.writes }).filter(([pin]) => pin !== entry.pin && !["Bool", ""].includes(pinType(part, pin)));
      const name = isOutput(part, entry.pin) && part.choices?.some(([k]) => k === "DestType") ? "DestType" : (part.choices?.[0]?.[0] ?? "");
      const literal = /^[-\d]/.test(full);
      if (name && !literal && (name === "DestType" || !others.some(([, v]) => !/^[-\d]/.test(String(v))))) next = setChoice(next, part.id, name, type);
    }
    if (next !== graph) sheet.change(next);
    if (!last) return;
    if (then === "stay") return sheet.focus();
    const holes = openPins(sheet.graph());
    const order = sheet.ladder() ? lad.order(sheet.graph()) : sheet.graph().parts.map((p) => p.id);
    const rank = (h: { part: number }) => order.indexOf(h.part);
    const at = rank(entry);
    const pins = (id: number) => { const p = sheet.graph().parts.find((x) => x.id === id)!; const { ins, outs } = pinsOf(p); return ["instance", ...ins.filter((n) => ABOVE.includes(n)), ...ins.filter((n) => !ABOVE.includes(n)), ...outs]; };
    const own = pins(entry.part).indexOf(entry.pin);
    const sorted = [...holes].sort((a, b) => rank(a) - rank(b));
    const hole = then === "next"
      ? sorted.find((h) => rank(h) > at || (h.part === entry.part && pins(h.part).indexOf(h.pin) > own))
      : sorted.reverse().find((h) => rank(h) < at || (h.part === entry.part && pins(h.part).indexOf(h.pin) < own));
    if (hole && text.trim()) this.write(entry.sheet, hole.part, hole.pin);
    else sheet.focus();
  }
  giveUp() {
    const { entry } = this;
    this.entry = null;
    this.picker = null;
    this.sheet(entry?.sheet ?? this.active)?.focus();
  }

  /** The empty box of F8. */
  emptyBox(at?: { x: number; y: number }) {
    const sheet = this.sheet();
    if (!sheet) return;
    const id = [...this.ids].at(-1) ?? this.cursor?.id ?? 0;
    const point = at ?? sheet.where(id, "") ?? sheet.where(0, "");
    if (point) this.picker = { sheet: sheet.key, spot: this.cursor, ...point };
  }
}

/** The element in front of the ways of which one begins with `id`. */
function parentOf(rungs: NonNullable<ReturnType<typeof parse>>, id: number): number {
  for (const seq of rungs) {
    if (seq.tails.some((s) => s.items[0]?.id === id)) return seq.items.at(-1)!.id;
    const found = parentOf(seq.tails, id);
    if (found) return found;
  }
  return 0;
}

/** The same thought in the other language: a contact is an input of a gate. */
function translated(what: Instruction, ladder: boolean): Instruction {
  if (!what.only || what.only === (ladder ? "LAD" : "FBD")) return what;
  const pick = (name: string) => INSTRUCTIONS().find((i) => i.name === name)!;
  if (ladder) return pick("Contact");
  return isContact({ name: what.name }) && what.name !== "Contact" && what.name !== "Not" ? pick(what.name === "PContact" ? "PBox" : "NBox") : pick("A");
}
