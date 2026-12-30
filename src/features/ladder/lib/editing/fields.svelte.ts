/** Editing one element: its fields in place, its dialog and its tags. */
import { t } from "../../../../shared/i18n/index.svelte";
import {
  TYPE_NAMES,
  convertElement,
  fieldsOf,
  tagSymbol,
  writeField,
} from "../../../../shared/ladder/elementFields";
import type { NewTag } from "../../../../shared/ladder/elementFields";
import { rungElements } from "../../../../shared/ladder/ladderPlace";
import { plc } from "../../../../shared/stores/plc.svelte";
import type { LadderElement, PaletteKind, PlcSymbol } from "../../../../shared/types";
import { symbolDraft } from "../../../symbols/symbolDraft.svelte";
import { Placing } from "./placing.svelte";

export class Fields extends Placing {
  /** A click or key of the toolbar: changes the chosen element, or puts in a new one. */
  pick(kind: PaletteKind) {
    const el = this.changedBy(kind);
    if (el) this.setType(el.id, kind as LadderElement["type"]);
    else this.insert(kind);
  }

  setType(id: string, type: LadderElement["type"]) {
    if (this.blocked()) return;
    const el = this.element(id);
    if (!el || el.type === type) return;
    this.replace(convertElement($state.snapshot(el) as LadderElement, type));
    plc.message = t("Zmieniono na: {0}", TYPE_NAMES()[type]);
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

  /** The value that Tab goes to: in this element, else in the next one of the network. */
  protected neighbour(at: { elementId: string; field: string }, step: 1 | -1) {
    const rung = this.rungOf(at.elementId);
    const all = (rung ? rungElements(rung) : []).flatMap((e) =>
      fieldsOf(e).map((f) => ({ elementId: e.id, field: f.key })),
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
  protected addTags(tags: NewTag[]) {
    return this.addSymbols(tags.map(tagSymbol));
  }

  protected async addSymbols(tags: PlcSymbol[]) {
    if (tags.length === 0) return;
    const error = await symbolDraft.addTags(tags);
    const text = tags.map((t) => `${t.name} = ${t.address_display}`).join(", ");
    plc.tell(error ? t("Nie dodano tagu {0}: {1}", text, error) : t("Dodano tag: {0}", text), !!error);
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
}
