/** Putting elements into a network: insert, copy, paste, move, remove. */
import { listed } from "../../../../shared/lib/listed";
import { t } from "../../../../shared/i18n/index.svelte";
import { TYPE_NAMES, fieldsOf, typeFamily } from "../../../../shared/ladder/elementFields";
import { createElement, isCoilType } from "../../../../shared/ladder/elements";
import { newId } from "../../../../shared/ladder/elements/_shared/id";
import { isCoilNode, makeParallelGroup } from "../../../../shared/ladder/ladderEdit";
import type { MoveDir } from "../../../../shared/ladder/ladderMove";
import {
  expandIds,
  openBranch,
  placeFragment,
  removeFromRung,
  rungElements,
  slotAfter,
} from "../../../../shared/ladder/ladderPlace";
import type { DropSlot, Fragment } from "../../../../shared/ladder/ladderPlace";
import { plc } from "../../../../shared/stores/plc.svelte";
import type { LadderElement, PaletteKind, Rung } from "../../../../shared/types";
import { clipElements, clipNetworks, freshFragment, freshNetworks } from "../../../../shared/ladder/ladderClipboard";
import type { LadderClip, Pasted } from "../../../../shared/ladder/ladderClipboard";
import { elementsText, networksText } from "./helpers";
import { Selection } from "./selection.svelte";

export class Placing extends Selection {
  // ── Clipboard ────────────────────────────────────────────────────────────

  protected clip(): LadderClip | null {
    const program = $state.snapshot(plc.program) as typeof plc.program;
    if (this.networks.length) return clipNetworks(program, this.networks);
    return clipElements(program, this.selection);
  }

  copy(): boolean {
    const clip = this.clip();
    if (!clip) {
      plc.problem = t("Najpierw zaznacz element lub nagłówek sieci.");
      return false;
    }
    this.clipboard = clip;
    plc.message = t("Skopiowano: {0}", this.clipText(clip));
    return true;
  }

  cut() {
    if (this.blocked() || !this.copy()) return;
    const text = this.clipText(this.clipboard!);
    this.remove();
    plc.message = t("Wycięto: {0}", text);
  }

  protected clipText(clip: LadderClip): string {
    if (clip.kind === "networks") return networksText(clip.rungs.length);
    const nodes = [...clip.part.logic, ...clip.part.coils];
    return elementsText(
      nodes.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n])).length,
    );
  }

  paste() {
    if (this.blocked()) return;
    if (!this.clipboard) {
      plc.problem = t("Schowek jest pusty.");
      return;
    }
    this.insertClip(this.clipboard, t("Wklejono"));
  }

  duplicate() {
    if (this.blocked()) return;
    const clip = this.clip();
    if (clip) this.insertClip(clip, t("Powielono"));
  }

  protected insertClip(clip: LadderClip, verb: string) {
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
        plc.problem = t("Grupy równoległej nie można wstawić do gałęzi. Zaznacz miejsce w głównym szeregu.");
        return;
      }
    }
    const numbers = renumbered.length ? t(" · nowe numery: {0}", listed(renumbered)) : "";
    plc.message = `${verb}: ${this.clipText(clip)}${numbers}`;
  }

  /** Below the chosen networks, else below the current one. */
  protected insertNetworks({ content, labels }: Pasted<Rung[]>) {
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
  protected put(part: Fragment, slot: DropSlot | null, labels: Record<string, string> = {}): boolean {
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
  protected insertSlot(coil: boolean): DropSlot | null {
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
      plc.message = t("Usunięto: {0}. Cofnij przywraca.", networksText(gone.size));
      return;
    }
    const rungs = this.rungs;
    const ids = expandIds(rungs, this.selection);
    if (ids.size === 0) return;
    this.apply(rungs.map((r) => removeFromRung(r, ids)), {}, ids);
    this.clear();
    // A branch chosen as the target may be gone or have another number now.
    if (plc.selectedRungId) plc.selectRung(plc.selectedRungId);
    plc.message = t("Usunięto: {0}", elementsText(ids.size));
  }

  move(dir: MoveDir) {
    if (this.blocked()) return;
    if (this.networks.length) {
      if (dir === "up" || dir === "down") this.moveNetworks(dir);
      return;
    }
    if (this.selection.length !== 1) {
      if (this.selection.length) plc.message = t("Kilka elementów naraz przesuniesz myszą.");
      return;
    }
    const id = this.selection[0]!;
    const rung = this.rungOf(id);
    if (rung && plc.canMoveInRung(rung.id, id, dir)) plc.moveInRung(rung.id, id, dir);
  }

  /** The element that an instruction of the toolbar changes instead of being put in: the one chosen, when it is of the same kind. */
  changedBy(kind: PaletteKind): LadderElement | null {
    const el = this.selection.length === 1 && !this.fresh ? this.element(this.selection[0]!) : null;
    return el && el.type !== kind && (typeFamily(el.type) as readonly string[]).includes(kind) ? el : null;
  }

  /** The red cross of an element. */
  removeOne(id: string) {
    if (this.blocked()) return;
    this.select(id);
    this.remove();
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
    this.justPut = el.id;
    plc.message = t("Wstawiono: {0}", TYPE_NAMES()[el.type]);
    this.editFirstField(el);
  }

  protected editFirstField(el: LadderElement) {
    const field = fieldsOf(el)[0];
    this.inline = field ? { elementId: el.id, field: field.key } : null;
  }

  protected newContact(): LadderElement {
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
        plc.problem = t("Zaznacz element, do którego ma powstać gałąź równoległa.");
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
    plc.message = t("Wstawiono blok równoległy");
    this.editFirstField(branches[0]![0]!);
    this.select(branches[0]![0]!.id);
  }

  protected applyBranch(rung: Rung, ids: string[], contact: LadderElement) {
    const rungs = this.rungs;
    const source = rungs.find((r) => r.id === rung.id)!;
    const inOne = ids.every((id) => this.owners.get(id) === rung.id);
    const next = inOne ? openBranch(source, ids, [contact]) : null;
    if (!next) {
      plc.problem = t("Gałąź może objąć jeden element albo elementy stojące obok siebie w szeregu.");
      return;
    }
    this.apply(rungs.map((r) => (r.id === rung.id ? next : r)));
    this.select(contact.id);
    plc.message = t("Dodano gałąź równoległą");
    this.editFirstField(contact);
  }

  // ── Editing on the diagram ───────────────────────────────────────────────

  startInline(elementId: string, field: string) {
    if (this.readOnly) return;
    this.select(elementId);
    this.inline = { elementId, field };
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
}
