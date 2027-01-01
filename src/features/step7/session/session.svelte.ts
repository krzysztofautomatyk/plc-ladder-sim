/** One block that is being written: its draft, the way back, and what is open and chosen in it. */
import { t } from "../../../shared/i18n/index.svelte";
import type { S7Note, S7Reason } from "../../../shared/types/s7";
import type { MirrorBody, MirrorNet } from "../../../shared/types/mirror";
import { faceOf } from "../model/calls";

interface State {
  body: MirrorBody;
  nets: number[];
}

/** Changes of one kind that follow each other within this time are one step back. */
const TOGETHER = 900;

export class Session {
  /** A new import gives new numbers, so the name counts. */
  readonly kind: string;
  readonly name: string;
  /** The CPU of the import, when it is not the first one. */
  readonly cpu: string;
  private now = $state.raw<State>({ body: null as unknown as MirrorBody, nets: [] });
  private saved = $state.raw<MirrorBody>();
  private text = "";
  /** The parameters that the calls were made for. */
  private face = "";
  notes = $state.raw<S7Note[]>([]);
  /** Why the running CPU has not taken this draft. */
  refused = $state.raw<S7Reason[]>([]);
  /** Whether it was refused together with other drafts. */
  together = false;
  private before = $state.raw<State[]>([]);
  private after = $state.raw<State[]>([]);
  private last = { kind: "", at: 0 };
  private nextNet = 1;

  /** What the page shows: it stays when another tab is looked at. */
  shut = $state.raw<ReadonlySet<number>>(new Set());
  network = $state(0);
  zoom = $state(1);
  scroll = 0;
  faceOpen = $state(false);

  // Not `$derived`: a draft is made in an effect of a page and outlives it, and a derived value of an effect that
  // is gone does not change any more.
  get body(): MirrorBody {
    return this.now.body;
  }
  /** A number for each network that stays with it when it moves. */
  get nets(): number[] {
    return this.now.nets;
  }
  get dirty(): boolean {
    return this.now.body !== this.saved;
  }
  /** The block that the project has, as text. */
  get base(): string {
    return this.text;
  }
  /** Calls of the block may not fit any more, also after it was applied. */
  get newFace(): boolean {
    return faceOf(this.body) !== this.face;
  }
  /** The calls have been seen to. */
  faceKnown() {
    this.face = faceOf(this.body);
    this.now = { ...this.now };
  }
  get canUndo(): boolean {
    return this.before.length > 0;
  }
  get canRedo(): boolean {
    return this.after.length > 0;
  }

  constructor(kind: string, name: string, body: MirrorBody, cpu = "") {
    this.kind = kind;
    this.name = name;
    this.cpu = cpu;
    this.start(body);
  }

  private start(body: MirrorBody) {
    this.now = { body, nets: body.networks.map(() => this.nextNet++) };
    this.saved = body;
    this.text = JSON.stringify(body);
    this.face = faceOf(body);
    this.before = [];
    this.after = [];
    this.notes = [];
    this.refused = [];
    this.last = { kind: "", at: 0 };
  }

  /** The block as the project has it. A draft stays; without one a newer block takes its place. */
  meet(body: MirrorBody) {
    if (this.dirty || body === this.saved || JSON.stringify(body) === this.text) return;
    this.start(body);
  }

  private put(next: State, kind: string) {
    if (next.body === this.now.body) return;
    const at = Date.now();
    const together = !!kind && kind === this.last.kind && at - this.last.at < TOGETHER && this.before.length > 0;
    if (!together) this.before = [...this.before.slice(-199), this.now];
    this.last = { kind, at };
    this.after = [];
    this.now = next;
  }

  /** Takes a change; several of one kind in a row, such as typing, are one step back. */
  set(body: MirrorBody, kind = "") {
    const nets = body.networks.map((_, i) => this.now.nets[i] ?? this.nextNet++);
    this.put({ body, nets }, kind);
  }

  net(id: number): MirrorNet | undefined {
    return this.body.networks[this.nets.indexOf(id)];
  }
  change(id: number, more: Partial<MirrorNet>, kind = "") {
    const at = this.nets.indexOf(id);
    if (at < 0) return;
    this.put({ nets: this.nets, body: { ...this.body, networks: this.body.networks.map((n, i) => (i === at ? { ...n, ...more } : n)) } }, kind && `${kind}${id}`);
  }
  /** Puts networks in behind another one; 0 is in front of all. */
  add(nets: MirrorNet[], behind: number | null = null): number {
    const at = behind === 0 ? 0 : behind === null ? this.nets.length : this.nets.indexOf(behind) + 1;
    const ids = nets.map(() => this.nextNet++);
    this.put({ nets: this.nets.toSpliced(at, 0, ...ids), body: { ...this.body, networks: this.body.networks.toSpliced(at, 0, ...nets) } }, "");
    this.network = ids.at(-1) ?? this.network;
    return this.network;
  }
  drop(id: number) {
    const at = this.nets.indexOf(id);
    if (at < 0) return;
    this.put({ nets: this.nets.toSpliced(at, 1), body: { ...this.body, networks: this.body.networks.toSpliced(at, 1) } }, "");
    if (this.network === id) this.network = this.nets[at] ?? this.nets[at - 1] ?? 0;
  }
  /** Moves a network to the place of another one. */
  shift(id: number, to: number) {
    const from = this.nets.indexOf(id);
    if (from < 0 || to < 0 || to >= this.nets.length || from === to) return;
    const move = <T>(all: T[]) => all.toSpliced(from, 1).toSpliced(to, 0, all[from]!);
    this.put({ nets: move(this.nets), body: { ...this.body, networks: move(this.body.networks) } }, "");
  }

  fold(id: number) {
    const next = new Set(this.shut);
    if (!next.delete(id)) next.add(id);
    this.shut = next;
  }

  undo() {
    const last = this.before.at(-1);
    if (!last) return;
    this.after = [this.now, ...this.after];
    this.before = this.before.slice(0, -1);
    this.now = last;
    this.last = { kind: "", at: 0 };
  }
  redo() {
    const [next, ...rest] = this.after;
    if (!next) return;
    this.before = [...this.before, this.now];
    this.after = rest;
    this.now = next;
    this.last = { kind: "", at: 0 };
  }

  /** This body is in the project now. */
  kept(body: MirrorBody, notes: S7Note[]) {
    this.saved = body;
    this.text = JSON.stringify(body);
    this.notes = notes;
  }

  /** For the question about unsaved work. */
  get label(): string {
    return t("Blok {0}", this.name);
  }
}
