/**
 * State and commands of the ladder editor: selection, clipboard, drag & drop and
 * editing on the diagram. The program itself stays in the PLC store; every
 * command replaces it once, so one Undo takes one command back.
 */
import { tick } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import type { Address, LadderElement, PaletteKind, PlcSymbol, Rung } from "../../../shared/lib/types";
import { validateProgramGraph } from "../../../shared/lib/projectPrograms";
import { plc } from "../../../shared/stores/plc.svelte";
import { createElement, isCoilType } from "../elements";
import { newId } from "../elements/_shared/id";
import { symbolDraft } from "../../symbols/symbolDraft.svelte";
import { trend } from "../../watch/trend.svelte";
import { formatAddress } from "./addressFormat";
import type { ReplacePlan } from "./addressReplace";
import {
  convertElement,
  fieldsOf,
  tagSymbol,
  TYPE_NAMES,
  writeField,
  type FieldContext,
  type NewTag,
} from "./elementFields";
import {
  clipElements,
  clipNetworks,
  freshFragment,
  freshNetworks,
  LABEL_KEY,
  type LadderClip,
  type Pasted,
} from "./ladderClipboard";
import { instanceOwner, lintPrograms, type LadderIssue } from "./ladderLint";
import { isCoilNode, makeParallelGroup } from "./ladderEdit";
import type { MoveDir } from "./ladderMove";
import {
  expandIds,
  moveToSlot,
  openBranch,
  pick,
  placeFragment,
  removeFromRung,
  rungElements,
  slotAfter,
  type DropSlot,
  type Fragment,
} from "./ladderPlace";
import { makeCopies, type CopyPlan } from "./shiftedCopies";
import { watchAddresses } from "./watchPick";
import { blockingIds, findElement, whyOff, type WhyPlace } from "./whyOff";

/** Larger commands with a window of their own. */
export type LadderDialog = "replace" | "templates" | "copies";

export type SelectMode = "single" | "toggle";

export interface LadderDrag {
  /** Elements that are moved, or nothing when an instruction is inserted. */
  ids: string[];
  kind: PaletteKind | null;
  label: string;
  /** Fits only on the output rail. */
  coil: boolean;
  /** Holds a parallel group, which cannot go into a branch. */
  group: boolean;
}

const DRAG_THRESHOLD = 5;
/** Distance from the edge of the canvas at which it scrolls while dragging. */
const SCROLL_EDGE = 48;

const counted = (n: number, one: string, few: string, many: string) => {
  const few34 = n % 10 >= 2 && n % 10 <= 4 && !(n % 100 >= 12 && n % 100 <= 14);
  return `${n} ${n === 1 ? one : few34 ? few : many}`;
};
const elementsText = (n: number) => counted(n, "element", "elementy", "elementów");
const networksText = (n: number) => counted(n, "sieć", "sieci", "sieci");

class LadderEditing {
  private chosen = $state<string[]>([]);
  private chosenNetworks = $state<string[]>([]);
  clipboard = $state.raw<LadderClip | null>(null);
  /** The value that is typed on the diagram right now. */
  inline = $state<{ elementId: string; field: string } | null>(null);
  /** Networks shown as a header only. Kept for the session, not in the project. */
  readonly collapsed = new SvelteSet<string>();
  dialog = $state<LadderDialog | null>(null);
  /** Simulation mode: the program is read-only. */
  readOnly = $state(false);
  /** Elements asked about, the current one last: each one led to the next. */
  private asked = $state.raw<string[]>([]);

  drag = $state.raw<LadderDrag | null>(null);
  dragAt = $state({ x: 0, y: 0 });
  /** Key of the slot under the pointer. */
  over = $state<string | null>(null);
  /** Watch section under the pointer; "" is the rest of that panel. */
  overWatch = $state<string | null>(null);
  copying = $state(false);

  /** Element or group id → its network, in the open program. */
  private owners = $derived.by(() => {
    const map = new Map<string, string>();
    for (const rung of plc.program.rungs) {
      for (const el of rungElements(rung)) map.set(el.id, rung.id);
      for (const n of rung.elements) map.set(n.id, rung.id);
    }
    return map;
  });

  /** Chosen elements that still exist: Undo or another program can drop them. */
  readonly selection = $derived(this.chosen.filter((id) => this.owners.has(id)));
  readonly selected = $derived(new Set(this.selection));
  readonly networks = $derived(
    this.chosenNetworks.filter((id) => plc.program.rungs.some((r) => r.id === id)),
  );

  readonly issues: LadderIssue[] = $derived.by(() => {
    const graph = validateProgramGraph(plc.programs, plc.mainProgramId, plc.controller === "siemens");
    const called = graph.errors.length ? undefined : new Set(graph.order);
    return lintPrograms(plc.programs, plc.memoryConfig, called);
  });
  /** Texts by element id, and by network id for faults of a whole network. */
  readonly issueTexts = $derived.by(() => {
    const map = new Map<string, string[]>();
    for (const i of this.issues) {
      if (i.programId !== plc.activeProgram.id) continue;
      const key = i.elementId ?? i.rungId;
      map.set(key, [...(map.get(key) ?? []), i.text]);
    }
    return map;
  });

  /** Why the element asked about is off, live; `null` when nothing is asked. */
  readonly why = $derived.by(() => {
    const id = this.asked.at(-1);
    if (!id) return null;
    return whyOff(id, {
      programs: plc.programs,
      mainProgramId: plc.mainProgramId,
      symbols: plc.symbols,
      memory: plc.memory,
      forces: plc.forces,
      runState: plc.status?.run_state ?? "stop",
      behind: plc.logicBehind,
      active: (x) => plc.isActive(x),
    });
  });
  /** What to mark on the diagram as the cause. */
  readonly blocking = $derived(new Set(this.why ? blockingIds(this.why.steps) : []));

  // ── Lookup ───────────────────────────────────────────────────────────────

  rungOf(id: string): Rung | null {
    const rungId = this.owners.get(id);
    return plc.program.rungs.find((r) => r.id === rungId) ?? null;
  }

  element(id: string): LadderElement | null {
    const rung = this.rungOf(id);
    return (rung && rungElements(rung).find((e) => e.id === id)) ?? null;
  }

  /** Ids that share the branch and the parallel group with an element. */
  siblings(id: string): { branch: string[]; group: string[] } {
    const rung = this.rungOf(id);
    const groups = rung
      ? [rung.or_branches ?? [], ...rung.elements.flatMap((n) => (n.type === "parallel" ? [n.branches] : []))]
      : [];
    const group = groups.find((branches) => branches.some((b) => b.some((e) => e.id === id))) ?? [];
    const branch = group.find((b) => b.some((e) => e.id === id)) ?? [];
    return { branch: branch.map((e) => e.id), group: group.flat().map((e) => e.id) };
  }

  get canPaste(): boolean {
    return this.clipboard !== null && !this.readOnly;
  }
  get hasSelection(): boolean {
    return this.selection.length > 0 || this.networks.length > 0;
  }

  fieldContext(): FieldContext {
    return {
      symbols: plc.symbols,
      memory: plc.memoryConfig,
      instanceOwner: (el, n) => instanceOwner(plc.programs, el, n),
    };
  }

  // ── Selection ────────────────────────────────────────────────────────────

  select(id: string, mode: SelectMode = "single") {
    const rung = this.rungOf(id);
    if (!rung) return;
    this.chosenNetworks = [];
    if (mode === "single") this.chosen = [id];
    else if (this.selected.has(id)) this.chosen = this.selection.filter((x) => x !== id);
    else this.chosen = [...this.selection, id];
    plc.selectRung(rung.id);
    // The open answer follows the selection.
    if (mode === "single" && this.asked.length && this.asked.at(-1) !== id) this.asked = [id];
  }

  /** A whole branch or parallel group. */
  selectMany(ids: string[]) {
    const rung = ids[0] && this.rungOf(ids[0]);
    if (!rung) return;
    this.chosenNetworks = [];
    this.chosen = [...ids];
    plc.selectRung(rung.id);
  }

  selectNetwork(rungId: string, mode: SelectMode = "single") {
    this.chosen = [];
    const old = this.networks;
    if (mode === "single") this.chosenNetworks = [rungId];
    else {
      this.chosenNetworks = old.includes(rungId)
        ? old.filter((x) => x !== rungId)
        : [...old, rungId];
    }
    plc.selectRung(rungId);
  }

  /** Only say where the next instruction goes; nothing for Delete to take. */
  target(rungId: string, branch?: number | { groupId: string; branch: number }) {
    this.clear();
    if (branch === undefined) plc.selectRung(rungId);
    else if (typeof branch === "number") plc.selectBranch(rungId, branch);
    else plc.selectParallelBranch(rungId, branch.groupId, branch.branch);
  }

  clear() {
    this.chosen = [];
    this.chosenNetworks = [];
  }

  /** Everything in the current network; asked again, every network. */
  selectAll() {
    const rung = plc.program.rungs.find((r) => r.id === plc.selectedRungId);
    const ids = rung ? rungElements(rung).map((e) => e.id) : [];
    if (ids.length > 0 && !this.networks.length && !ids.every((id) => this.selected.has(id))) {
      this.chosen = ids;
      return;
    }
    this.chosen = [];
    this.chosenNetworks = plc.program.rungs.map((r) => r.id);
  }

  // ── Changing the program ─────────────────────────────────────────────────

  private apply(rungs: Rung[], labels: Record<string, string> = {}, gone: Iterable<string> = []) {
    const metadata = { ...(plc.program.metadata ?? {}) };
    for (const id of gone) delete metadata[LABEL_KEY + id];
    for (const [id, label] of Object.entries(labels)) metadata[LABEL_KEY + id] = label;
    plc.program = { ...plc.program, rungs, metadata };
  }

  private get rungs(): Rung[] {
    return $state.snapshot(plc.program.rungs) as Rung[];
  }

  private blocked(): boolean {
    if (this.readOnly) plc.message = "Tryb symulacji: program jest tylko do odczytu.";
    return this.readOnly;
  }

  // ── Clipboard ────────────────────────────────────────────────────────────

  private clip(): LadderClip | null {
    const program = $state.snapshot(plc.program) as typeof plc.program;
    if (this.networks.length) return clipNetworks(program, this.networks);
    return clipElements(program, this.selection);
  }

  copy(): boolean {
    const clip = this.clip();
    if (!clip) {
      plc.message = "Najpierw zaznacz element lub nagłówek sieci.";
      return false;
    }
    this.clipboard = clip;
    plc.message = `Skopiowano: ${this.clipText(clip)}`;
    return true;
  }

  cut() {
    if (this.blocked() || !this.copy()) return;
    const text = this.clipText(this.clipboard!);
    this.remove();
    plc.message = `Wycięto: ${text}`;
  }

  private clipText(clip: LadderClip): string {
    if (clip.kind === "networks") return networksText(clip.rungs.length);
    const nodes = [...clip.part.logic, ...clip.part.coils];
    return elementsText(
      nodes.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n])).length,
    );
  }

  paste() {
    if (this.blocked()) return;
    if (!this.clipboard) {
      plc.message = "Schowek jest pusty.";
      return;
    }
    this.insertClip(this.clipboard, "Wklejono");
  }

  duplicate() {
    if (this.blocked()) return;
    const clip = this.clip();
    if (clip) this.insertClip(clip, "Powielono");
  }

  private insertClip(clip: LadderClip, verb: string) {
    let renumbered: string[];
    if (clip.kind === "networks") {
      const pasted = freshNetworks(clip.rungs, clip.labels, plc.programs);
      renumbered = pasted.renumbered;
      this.insertNetworks(pasted);
    } else {
      const pasted = freshFragment(clip.part, clip.labels, plc.programs);
      renumbered = pasted.renumbered;
      const { logic } = pasted.content;
      if (!this.put(pasted.content, this.insertSlot(logic.length === 0), pasted.labels)) {
        plc.message = "Grupy równoległej nie można wstawić do gałęzi. Zaznacz miejsce w głównym szeregu.";
        return;
      }
    }
    const numbers = renumbered.length ? ` · nowe numery: ${renumbered.join(", ")}` : "";
    plc.message = `${verb}: ${this.clipText(clip)}${numbers}`;
  }

  /** Below the chosen networks, else below the current one. */
  private insertNetworks({ content, labels }: Pasted<Rung[]>) {
    const rungs = this.rungs;
    const after = this.networks.length ? this.networks : [plc.selectedRungId];
    const last = Math.max(...after.map((id) => rungs.findIndex((r) => r.id === id)));
    const at = last < 0 ? rungs.length : last + 1;
    this.apply([...rungs.slice(0, at), ...content, ...rungs.slice(at)], labels);
    this.chosen = [];
    this.chosenNetworks = content.map((r) => r.id);
    plc.selectRung(content[0]!.id);
  }

  /** Insert a ready fragment, making a network when there is none. */
  private put(part: Fragment, slot: DropSlot | null, labels: Record<string, string> = {}): boolean {
    let rungs = this.rungs;
    let at = slot;
    if (!at) {
      const rung: Rung = { id: newId("rung"), comment: "", enabled: true, or_branches: [], elements: [] };
      rungs = [...rungs, rung];
      at = { rungId: rung.id, kind: "series", index: 0 };
    }
    const next = placeFragment(rungs, part, at);
    if (!next) return false;
    this.apply(next, labels);
    const nodes = [...part.logic, ...part.coils];
    this.chosenNetworks = [];
    this.chosen = nodes.flatMap((n) =>
      n.type === "parallel" ? n.branches.flat().map((e) => e.id) : [n.id],
    );
    plc.selectRung(at.rungId);
    return true;
  }

  /** Where something new goes: after the selection, else the chosen branch, else the end. */
  private insertSlot(coil: boolean): DropSlot | null {
    const last = this.selection.at(-1);
    const rung = last
      ? this.rungOf(last)
      : (plc.program.rungs.find((r) => r.id === plc.selectedRungId) ?? plc.program.rungs.at(-1));
    if (!rung) return null;
    const rungId = rung.id;
    if (last) {
      const slot = slotAfter(rung, last);
      if (slot && (slot.kind === "coil") === coil) return slot;
    } else if (!coil && plc.selectedRungId === rungId) {
      const par = plc.selectedParallel;
      if (par) {
        return { rungId, kind: "par", groupId: par.groupId, branch: par.branch, index: Infinity };
      }
      if (plc.selectedBranch != null) {
        return { rungId, kind: "or", branch: plc.selectedBranch, index: Infinity };
      }
    }
    return { rungId, kind: coil ? "coil" : "series", index: Infinity };
  }

  // ── Commands on the selection ────────────────────────────────────────────

  remove() {
    if (this.blocked()) return;
    if (this.networks.length) {
      const gone = new Set(this.networks);
      const rungs = this.rungs;
      const first = rungs.findIndex((r) => gone.has(r.id));
      const left = rungs.filter((r) => !gone.has(r.id));
      const ids = rungs.filter((r) => gone.has(r.id)).flatMap(rungElements).map((e) => e.id);
      this.apply(left, {}, ids);
      this.clear();
      const next = left[Math.min(first, left.length - 1)];
      if (next) plc.selectRung(next.id);
      else plc.selectedRungId = null;
      plc.message = `Usunięto: ${networksText(gone.size)}. Cofnij przywraca.`;
      return;
    }
    const rungs = this.rungs;
    const ids = expandIds(rungs, this.selection);
    if (ids.size === 0) return;
    this.apply(rungs.map((r) => removeFromRung(r, ids)), {}, ids);
    this.clear();
    // A branch chosen as the target may be gone or have another number now.
    if (plc.selectedRungId) plc.selectRung(plc.selectedRungId);
    plc.message = `Usunięto: ${elementsText(ids.size)}`;
  }

  move(dir: MoveDir) {
    if (this.blocked()) return;
    if (this.networks.length) {
      if (dir === "up" || dir === "down") this.moveNetworks(dir);
      return;
    }
    if (this.selection.length !== 1) {
      if (this.selection.length) plc.message = "Kilka elementów naraz przesuniesz myszą.";
      return;
    }
    const id = this.selection[0]!;
    const rung = this.rungOf(id);
    if (rung && plc.canMoveInRung(rung.id, id, dir)) plc.moveInRung(rung.id, id, dir);
  }

  /** Insert an instruction and let its address be typed at once. */
  insert(kind: PaletteKind, slot?: DropSlot) {
    if (this.blocked()) return;
    if (plc.view !== "ladder") plc.setView("ladder");
    if (kind === "or_branch") {
      this.addBranch();
      return;
    }
    const { logic, coils } = freshFragment(
      { logic: isCoilType(kind) ? [] : [createElement(kind)], coils: isCoilType(kind) ? [createElement(kind)] : [] },
      {},
      plc.programs,
    ).content;
    if (!this.put({ logic, coils }, slot ?? this.insertSlot(coils.length > 0))) return;
    const el = (logic[0] ?? coils[0]) as LadderElement;
    plc.message = `Wstawiono: ${TYPE_NAMES[el.type]}`;
    this.editFirstField(el);
  }

  private editFirstField(el: LadderElement) {
    const field = fieldsOf(el.type)[0];
    this.inline = field ? { elementId: el.id, field: field.key } : null;
  }

  private newContact(): LadderElement {
    return createElement("contact_no");
  }

  /** A branch around the selection; without one, along the left rail. */
  addBranch() {
    if (this.blocked()) return;
    const contact = this.newContact();
    const ids = this.selection;
    if (ids.length === 0) {
      const rung = plc.program.rungs.find((r) => r.id === plc.selectedRungId) ?? plc.program.rungs.at(-1);
      const first = rung?.or_branches?.at(-1)?.[0] ?? rung?.elements[0];
      if (!rung || !first || first.type !== "parallel" && isCoilType(first.type)) {
        plc.message = "Zaznacz element, do którego ma powstać gałąź równoległa.";
        return;
      }
      this.applyBranch(rung, [first.id], contact);
      return;
    }
    const rung = this.rungOf(ids[0]!);
    if (rung) this.applyBranch(rung, ids, contact);
  }

  /** A ready pair of parallel contacts in the series. */
  insertBlock() {
    if (this.blocked()) return;
    const branches = [[this.newContact()], [this.newContact()]];
    const part = { logic: [makeParallelGroup(newId("par"), branches)], coils: [] };
    let slot = this.insertSlot(false);
    // A group cannot stand in a branch: it goes after the group of that branch.
    if (slot && slot.kind !== "series") {
      const rung = plc.program.rungs.find((r) => r.id === slot!.rungId)!;
      const group = slot.kind === "par" ? slot.groupId : "";
      const at = rung.elements.filter((n) => !isCoilNode(n)).findIndex((n) => n.id === group);
      slot = { rungId: rung.id, kind: "series", index: at + 1 };
    }
    if (!this.put(part, slot)) return;
    plc.message = "Wstawiono blok równoległy";
    this.editFirstField(branches[0]![0]!);
    this.select(branches[0]![0]!.id);
  }

  private applyBranch(rung: Rung, ids: string[], contact: LadderElement) {
    const rungs = this.rungs;
    const source = rungs.find((r) => r.id === rung.id)!;
    const inOne = ids.every((id) => this.owners.get(id) === rung.id);
    const next = inOne ? openBranch(source, ids, [contact]) : null;
    if (!next) {
      plc.message = "Gałąź może objąć jeden element albo elementy stojące obok siebie w szeregu.";
      return;
    }
    this.apply(rungs.map((r) => (r.id === rung.id ? next : r)));
    this.select(contact.id);
    plc.message = "Dodano gałąź równoległą";
    this.editFirstField(contact);
  }

  setType(id: string, type: LadderElement["type"]) {
    if (this.blocked()) return;
    const el = this.element(id);
    if (!el || el.type === type) return;
    this.replace(convertElement($state.snapshot(el) as LadderElement, type));
    plc.message = `Zmieniono na: ${TYPE_NAMES[type]}`;
  }

  /** Replace an element wherever it stands. */
  replace(el: LadderElement, label?: string) {
    const swap = (e: LadderElement) => (e.id === el.id ? el : e);
    const rungs = this.rungs.map((r) =>
      r.id !== this.owners.get(el.id)
        ? r
        : {
            ...r,
            or_branches: r.or_branches.map((b) => b.map(swap)),
            elements: r.elements.map((n) =>
              n.type === "parallel" ? { ...n, branches: n.branches.map((b) => b.map(swap)) } : swap(n),
            ),
          },
    );
    if (label === undefined) this.apply(rungs);
    else {
      const text = label.trim().slice(0, 10);
      this.apply(rungs, text ? { [el.id]: text } : {}, [el.id]);
    }
  }

  // ── Editing on the diagram ───────────────────────────────────────────────

  startInline(elementId: string, field: string) {
    if (this.readOnly) return;
    this.select(elementId);
    this.inline = { elementId, field };
  }

  /** The value that Tab goes to: in this element, else in the next one of the network. */
  private neighbour(at: { elementId: string; field: string }, step: 1 | -1) {
    const rung = this.rungOf(at.elementId);
    const all = (rung ? rungElements(rung) : []).flatMap((e) =>
      fieldsOf(e.type).map((f) => ({ elementId: e.id, field: f.key })),
    );
    const i = all.findIndex((x) => x.elementId === at.elementId && x.field === at.field);
    return i < 0 ? null : (all[i + step] ?? null);
  }

  /**
   * Accept typed text. Returns why it was refused, else null. `step` goes on to
   * the next value (1) or back to the previous one (-1).
   */
  commitInline(text: string, step: 0 | 1 | -1 = 0): string | null {
    const at = this.inline;
    const el = at && this.element(at.elementId);
    if (!at || !el) {
      this.inline = null;
      return null;
    }
    const before = $state.snapshot(el) as LadderElement;
    const result = writeField(before, at.field, text, this.fieldContext());
    if (!result.ok) return result.error;
    const following = step ? this.neighbour(at, step) : null;
    if (following && following.elementId !== el.id) this.select(following.elementId);
    this.inline = following;
    if (result.tag) void this.addTags([result.tag]);
    if (JSON.stringify(result.element) !== JSON.stringify(before)) {
      this.replace(result.element);
      void this.load();
    }
    return null;
  }

  cancelInline() {
    this.inline = null;
  }

  /** Tags that were named together with an address. */
  private addTags(tags: NewTag[]) {
    return this.addSymbols(tags.map(tagSymbol));
  }

  private async addSymbols(tags: PlcSymbol[]) {
    if (tags.length === 0) return;
    const error = await symbolDraft.addTags(tags);
    const text = tags.map((t) => `${t.name} = ${t.address_display}`).join(", ");
    plc.message = error ? `Nie dodano tagu ${text}: ${error}` : `Dodano tag: ${text}`;
  }

  /** Result of the properties dialog. */
  applyDialog(el: LadderElement, label: string, tags: NewTag[] = []) {
    this.replace(el, label);
    void this.addTags(tags);
    plc.closeElementEditor();
    void this.load();
  }

  openProperties(id: string) {
    const el = this.element(id);
    const rung = this.rungOf(id);
    if (!el || !rung || this.blocked()) return;
    this.inline = null;
    this.select(id);
    plc.openElementEditor(rung.id, el);
  }

  /** The history has to see the edit before the store is busy with loading. */
  private async load() {
    await tick();
    await plc.pushProgram();
  }

  // ── Larger commands ──────────────────────────────────────────────────────

  openDialog(dialog: LadderDialog) {
    if (this.blocked()) return;
    if (plc.activeProgram.kind === "main" && dialog !== "replace") return;
    this.inline = null;
    if (dialog === "copies" && this.sourceNetworks().length === 0) {
      plc.message = "Najpierw zaznacz sieć, która ma mieć kopie.";
      return;
    }
    this.dialog = dialog;
  }

  /** The chosen networks, else those of the chosen elements, else the current one. */
  sourceNetworks(): Rung[] {
    const ids = new Set<string | null>(
      this.networks.length
        ? this.networks
        : this.selection.length
          ? this.selection.map((id) => this.owners.get(id)!)
          : [plc.selectedRungId],
    );
    return this.rungs.filter((r) => ids.has(r.id));
  }

  /** Their labels, by element id. */
  labelsOf(rungs: Rung[]): Record<string, string> {
    return Object.fromEntries(
      rungs.flatMap(rungElements).flatMap(({ id }) => {
        const label = plc.program.metadata?.[LABEL_KEY + id];
        return label ? [[id, label]] : [];
      }),
    );
  }

  /** First address of the selection, to begin a replacement with. */
  get firstAddress(): string {
    const el = this.selection.length ? this.element(this.selection[0]!) : null;
    return el ? (watchAddresses([el]).at("timer_index" in el || "counter_index" in el ? 1 : 0) ?? "") : "";
  }

  replaceAddress(plan: ReplacePlan, from: Address, to: Address, moveTag: boolean, inWatch: boolean) {
    if (this.blocked() || plan.error) return;
    const [old, next] = [formatAddress(from), formatAddress(to)];
    plc.replaceRungs(plan.changes);
    if (inWatch) {
      // T0 stands for the whole timer: its measured time gets the new number too.
      const [a, b] = [old, next].map((x) => x.match(/^([TC])V?(\d+)$/));
      const pairs =
        a && b && a[1] === b[1]
          ? ["", "V"].map((v) => [`${a[1]}${v}${a[2]}`, `${b[1]}${v}${b[2]}`] as const)
          : [[old, next] as const];
      for (const [was, is] of pairs) plc.replaceWatchAddress(was, is);
    }
    this.dialog = null;
    const done = `Zamieniono ${old} na ${next}: ${counted(plan.places.length, "miejsce", "miejsca", "miejsc")}`;
    plc.message = done;
    void this.finishReplace(moveTag ? plan.tag : null, to, done);
  }

  private async finishReplace(tag: PlcSymbol | null, to: Address, done: string) {
    if (tag) {
      const error = await symbolDraft.moveTag(tag.id, to.area, to.index);
      plc.message = error ? `${done}. Tag ${tag.name} został na miejscu: ${error}` : `${done}, razem z tagiem ${tag.name}`;
    }
    await this.load();
  }

  insertTemplate(name: string, rungs: Rung[], labels: Record<string, string>, tags: NewTag[]) {
    if (this.blocked()) return;
    if (plc.view !== "ladder") plc.setView("ladder");
    this.insertClip({ kind: "networks", rungs, labels }, name);
    this.dialog = null;
    void this.addTags(tags);
    void this.load();
  }

  insertCopies(plan: CopyPlan) {
    if (this.blocked() || plan.errors.length) return;
    // The copies go below the originals, whatever part of them was chosen.
    this.chosenNetworks = this.sourceNetworks().map((r) => r.id);
    const made = makeCopies(plan, plc.programs);
    this.insertNetworks(made);
    this.dialog = null;
    const numbers = made.renumbered.length ? ` · nowe numery: ${made.renumbered.join(", ")}` : "";
    plc.message = `Dodano kopie: ${networksText(made.content.length)}${numbers}`;
    void this.addSymbols(plan.tags);
    void this.load();
  }

  // ── Why is it off? ───────────────────────────────────────────────────────

  /** About the element, else the selected one, else the coil of the current network. */
  askWhy(id = this.selection.at(-1)) {
    const rung = plc.program.rungs.find((r) => r.id === (this.networks[0] ?? plc.selectedRungId));
    const all = rung ? rungElements(rung) : [];
    const about = id ?? (all.find(isCoilNode) ?? all.at(-1))?.id;
    if (!about || !this.element(about)) {
      plc.message = "Najpierw zaznacz cewkę albo inny element.";
      return;
    }
    if (plc.view !== "ladder") plc.setView("ladder");
    this.inline = null;
    this.asked = [about];
  }

  closeWhy() {
    this.asked = [];
  }

  /** Go to an element that the answer names, and ask about that one. */
  followWhy(to: Pick<WhyPlace, "programId" | "elementId">) {
    this.showAsked([...this.asked, to.elementId]);
  }

  get canGoBack(): boolean {
    return this.asked.length > 1;
  }

  backWhy() {
    if (this.canGoBack) this.showAsked(this.asked.slice(0, -1));
  }

  private showAsked(trail: string[]) {
    const id = trail.at(-1)!;
    const spot = findElement(plc.programs, id);
    if (!spot) return;
    this.collapsed.delete(spot.rung.id);
    plc.jumpToRung(spot.unit.id, spot.rung.id, id);
    this.asked = trail;
    this.select(id);
  }

  // ── Watch table ──────────────────────────────────────────────────────────

  /** Elements of the selection, or of the chosen networks. */
  private chosenElements(): LadderElement[] {
    const nets = new Set(this.networks);
    return plc.program.rungs
      .flatMap((r) => (nets.has(r.id) ? rungElements(r) : rungElements(r).filter((e) => this.selected.has(e.id))));
  }

  /** Show the signals of the selection in the open Watch table. */
  addToWatch(sectionId?: string, elements = this.chosenElements()) {
    if (elements.length === 0) {
      plc.message = "Najpierw zaznacz element lub nagłówek sieci.";
      return;
    }
    const addresses = watchAddresses(elements);
    if (addresses.length === 0) {
      plc.message = "Ten element nie ma żadnego adresu do obserwowania.";
      return;
    }
    const done = plc.addWatchAddresses(addresses, sectionId);
    if (!done) return;
    if (plc.watchDock === "hidden") plc.setWatchDock("docked", true);
    const old = done.skipped.length ? ` · już były: ${done.skipped.join(", ")}` : "";
    plc.message = done.added.length
      ? `Dodano do Watch: ${done.added.join(", ")}${old}`
      : `W tabeli Watch już są: ${done.skipped.join(", ")}`;
    void this.showWatchSection(done.sectionId);
  }

  /** The signals of the selection on the time chart, and in Watch with it. */
  showOnChart(elements = this.chosenElements()) {
    this.addToWatch(undefined, elements);
    const addresses = watchAddresses(elements);
    if (addresses.length) trend.show(addresses);
  }

  private async showWatchSection(id: string) {
    await tick();
    if (typeof document === "undefined") return;
    document.querySelector(`[data-watch-section="${id}"]`)?.scrollIntoView({ block: "nearest" });
  }

  // ── Networks ─────────────────────────────────────────────────────────────

  addNetwork(where: "above" | "below" = "below", rungId = plc.selectedRungId) {
    if (this.blocked()) return;
    if (plc.view !== "ladder") plc.setView("ladder");
    const rungs = this.rungs;
    const ref = rungs.findIndex((r) => r.id === rungId);
    const at = ref < 0 ? rungs.length : where === "above" ? ref : ref + 1;
    const contact = this.newContact();
    const rung: Rung = {
      id: newId("rung"),
      comment: "",
      enabled: true,
      or_branches: [],
      elements: [contact, createElement("coil")],
    };
    this.apply([...rungs.slice(0, at), rung, ...rungs.slice(at)]);
    this.select(contact.id);
    plc.message = `Dodano Network ${at + 1}`;
    this.editFirstField(contact);
  }

  moveNetworks(dir: "up" | "down") {
    if (this.blocked()) return;
    const moving = new Set(this.networks.length ? this.networks : [plc.selectedRungId]);
    const rungs = this.rungs;
    const step = dir === "up" ? 1 : -1;
    const from = dir === "up" ? 0 : rungs.length - 1;
    let changed = false;
    // Each one swaps with its neighbour, unless that one is moving too.
    for (let i = from + step; i >= 0 && i < rungs.length; i += step) {
      const other = i - step;
      if (moving.has(rungs[i]!.id) && !moving.has(rungs[other]!.id)) {
        [rungs[i], rungs[other]] = [rungs[other]!, rungs[i]!];
        changed = true;
      }
    }
    if (changed) this.apply(rungs);
  }

  toggleCollapsed(rungId: string) {
    if (!this.collapsed.delete(rungId)) this.collapsed.add(rungId);
  }

  collapseAll(collapse: boolean) {
    for (const r of plc.program.rungs) {
      if (collapse) this.collapsed.add(r.id);
      else this.collapsed.delete(r.id);
    }
  }

  /** Go to the next fault after the current network. */
  showNextIssue() {
    if (this.issues.length === 0) return;
    const here = this.issues.findIndex((i) => i.rungId === plc.selectedRungId && (!i.elementId || this.selected.has(i.elementId)));
    const issue = this.issues[(here + 1) % this.issues.length]!;
    this.collapsed.delete(issue.rungId);
    plc.jumpToRung(issue.programId, issue.rungId, issue.elementId);
    if (issue.elementId && this.element(issue.elementId)) this.select(issue.elementId);
    else this.target(issue.rungId);
    plc.message = `Network ${issue.network}: ${issue.text}`;
  }

  // ── Drag & drop ──────────────────────────────────────────────────────────
  // Pointer events, not HTML5 drag & drop: the desktop window takes the latter.

  /** `group` holds every element of the parallel group that was grabbed by its bus. */
  dragElement(e: PointerEvent, id: string, group?: string[]) {
    const el = this.element(id);
    if (!el) return;
    this.trackPointer(e, () => {
      if (group) this.selectMany(group);
      else if (!this.selected.has(id)) this.select(id);
      const ids = this.selection;
      const part = pick(this.rungs, ids);
      const address = "address" in el ? formatAddress(el.address) : "";
      return {
        ids,
        kind: null,
        label:
          ids.length > 1 ? elementsText(ids.length) : `${TYPE_NAMES[el.type]} ${address}`.trim(),
        coil: part.logic.length === 0,
        group: part.logic.some((n) => n.type === "parallel"),
      };
    });
  }

  dragInstruction(e: PointerEvent, kind: PaletteKind) {
    if (this.readOnly || kind === "or_branch") return;
    this.trackPointer(e, () => ({
      ids: [],
      kind,
      label: TYPE_NAMES[kind],
      coil: isCoilType(kind),
      group: false,
    }));
  }

  drop(key: string, copy: boolean, drag: LadderDrag) {
    const slot = JSON.parse(key) as DropSlot;
    if (drag.kind) {
      this.insert(drag.kind, slot);
      return;
    }
    const rungs = this.rungs;
    if (copy) {
      const clip = clipElements({ ...plc.program, rungs }, drag.ids);
      if (clip?.kind !== "elements") return;
      const pasted = freshFragment(clip.part, clip.labels, plc.programs);
      if (this.put(pasted.content, slot, pasted.labels)) plc.message = "Skopiowano w nowe miejsce";
      return;
    }
    const next = moveToSlot(rungs, drag.ids, slot);
    if (!next) return;
    this.apply(next);
    this.chosen = drag.ids;
    plc.selectRung(slot.rungId);
    plc.message = "Przeniesiono";
  }

  private trackPointer(down: PointerEvent, begin: () => LadderDrag) {
    if (down.button !== 0) return;
    let scroll = 0;
    let frame = 0;
    const canvas = document.querySelector<HTMLElement>(".editor-canvas");

    const autoScroll = () => {
      frame = 0;
      if (!scroll || !canvas) return;
      canvas.scrollTop += scroll;
      frame = requestAnimationFrame(autoScroll);
    };
    const update = (e: PointerEvent) => {
      this.dragAt = { x: e.clientX, y: e.clientY };
      this.copying = e.altKey || e.ctrlKey;
      const under = document.elementFromPoint(e.clientX, e.clientY);
      this.over = (!this.readOnly && under?.closest<HTMLElement>("[data-slot]")?.dataset.slot) || null;
      const watch = this.drag?.ids.length ? under?.closest<HTMLElement>("[data-watch-section]") : null;
      this.overWatch = watch?.dataset.watchSection ?? null;
      scroll = 0;
      if (!canvas) return;
      const box = canvas.getBoundingClientRect();
      // The panel next to the diagram is not its edge.
      if (e.clientX < box.left || e.clientX > box.right) return;
      const above = box.top + SCROLL_EDGE - e.clientY;
      const below = e.clientY - (box.bottom - SCROLL_EDGE);
      scroll = above > 0 ? -Math.min(above, SCROLL_EDGE) / 3 : below > 0 ? Math.min(below, SCROLL_EDGE) / 3 : 0;
      if (scroll && !frame) frame = requestAnimationFrame(autoScroll);
    };
    const move = (e: PointerEvent) => {
      if (!this.drag) {
        if (Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < DRAG_THRESHOLD) return;
        this.inline = null;
        this.drag = begin();
        document.body.classList.add("lad-dragging");
      }
      e.preventDefault();
      update(e);
    };
    const end = (commit: boolean) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", key, true);
      if (frame) cancelAnimationFrame(frame);
      scroll = 0;
      const { drag, over, overWatch, copying } = this;
      if (!drag) return;
      document.body.classList.remove("lad-dragging");
      this.drag = null;
      this.over = null;
      this.overWatch = null;
      this.copying = false;
      swallowClick();
      if (!commit) return;
      if (overWatch !== null) {
        const ids = new Set(drag.ids);
        this.addToWatch(overWatch, plc.program.rungs.flatMap(rungElements).filter((x) => ids.has(x.id)));
      } else if (over) this.drop(over, copying, drag);
    };
    const up = () => end(true);
    const cancel = () => end(false);
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !this.drag) return;
      e.preventDefault();
      e.stopPropagation();
      end(false);
    };
    window.addEventListener("pointermove", move, { passive: false });
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", key, true);
  }
}

/** The release of a drag is also a click on whatever lies under the pointer. */
function swallowClick() {
  const swallow = (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
  };
  window.addEventListener("click", swallow, { capture: true, once: true });
  setTimeout(() => window.removeEventListener("click", swallow, true), 0);
}

export const ladder = new LadderEditing();
