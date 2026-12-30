/** What is chosen, what is wrong with it and what the fields show. */
import { t } from "../../../../shared/i18n/index.svelte";
import type { FieldContext } from "../../../../shared/ladder/elementFields";
import { instanceOwner, lintPrograms } from "../../../../shared/ladder/ladderLint";
import type { LadderIssue } from "../../../../shared/ladder/ladderLint";
import { rungElements } from "../../../../shared/ladder/ladderPlace";
import { blockingIds, whyOff } from "../../../../shared/ladder/whyOff";
import { validateProgramGraph } from "../../../../shared/project/projectPrograms";
import { plc } from "../../../../shared/stores/plc.svelte";
import type { LadderElement, Rung } from "../../../../shared/types";
import { LABEL_KEY } from "../../../../shared/ladder/ladderClipboard";
import type { LadderClip } from "../../../../shared/ladder/ladderClipboard";
import { watchAddresses } from "../watchPick";
import type { LadderDialog, LadderDrag, SelectMode } from "./helpers";
import { tick } from "svelte";
import { SvelteSet } from "svelte/reactivity";

const EMPTY: Rung = { id: "", comment: "", enabled: true, or_branches: [], elements: [] };

export class Selection {
  protected chosen = $state<string[]>([]);
  protected chosenNetworks = $state<string[]>([]);
  /** Just put in: the next instruction goes behind it. It is not chosen to be changed until one clicks it. */
  protected justPut = $state("");
  clipboard = $state.raw<LadderClip | null>(null);
  /** The value that is typed on the diagram right now. */
  inline = $state<{ elementId: string; field: string } | null>(null);
  /** Networks shown as a header only. Kept for the session, not in the project. */
  readonly collapsed = new SvelteSet<string>();
  dialog = $state<LadderDialog | null>(null);
  /** Simulation mode: the program is read-only. */
  readOnly = $state(false);
  /** Elements asked about, the current one last: each one led to the next. */
  protected asked = $state.raw<string[]>([]);

  drag = $state.raw<LadderDrag | null>(null);
  dragAt = $state({ x: 0, y: 0 });
  /** Key of the slot under the pointer. */
  over = $state<string | null>(null);
  /** Watch section under the pointer; "" is the rest of that panel. */
  overWatch = $state<string | null>(null);
  copying = $state(false);

  /** Element or group id → its network, in the open program. */
  protected owners = $derived.by(() => {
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
  readonly fresh = $derived(this.selection.length === 1 && this.selection[0] === this.justPut ? this.justPut : "");
  /** The one element that Tab goes to; the arrows walk from there. A folded network shows none. */
  readonly stop = $derived.by(() => {
    const last = this.selection.at(-1);
    if (last && !this.collapsed.has(this.owners.get(last)!)) return last;
    const open = plc.program.rungs.filter((r) => !this.collapsed.has(r.id));
    const near = open.find((r) => r.id === plc.selectedRungId && rungElements(r).length > 0);
    return rungElements(near ?? open.find((r) => rungElements(r).length > 0) ?? { ...EMPTY })[0]?.id ?? "";
  });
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
    this.justPut = "";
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

  protected apply(rungs: Rung[], labels: Record<string, string> = {}, gone: Iterable<string> = []) {
    const metadata = { ...(plc.program.metadata ?? {}) };
    for (const id of gone) delete metadata[LABEL_KEY + id];
    for (const [id, label] of Object.entries(labels)) metadata[LABEL_KEY + id] = label;
    plc.program = { ...plc.program, rungs, metadata };
  }

  protected get rungs(): Rung[] {
    return $state.snapshot(plc.program.rungs) as Rung[];
  }

  protected blocked(): boolean {
    if (this.readOnly) plc.problem = t("Tryb symulacji: program jest tylko do odczytu.");
    return this.readOnly;
  }

  /** The history has to see the edit before the store is busy with loading. */
  protected async load() {
    await tick();
    await plc.pushProgram();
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

  // ── Watch table ──────────────────────────────────────────────────────────

  /** Elements of the selection, or of the chosen networks. */
  protected chosenElements(): LadderElement[] {
    const nets = new Set(this.networks);
    return plc.program.rungs
      .flatMap((r) => (nets.has(r.id) ? rungElements(r) : rungElements(r).filter((e) => this.selected.has(e.id))));
  }
}
