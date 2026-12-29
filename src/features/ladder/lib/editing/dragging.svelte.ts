/** Dragging elements and instructions with the pointer. */
import { t } from "../../../../shared/i18n/index.svelte";
import { formatAddress } from "../../../../shared/ladder/address/addressFormat";
import { TYPE_NAMES } from "../../../../shared/ladder/elementFields";
import { isCoilType } from "../../../../shared/ladder/elements";
import { moveToSlot, pick, rungElements } from "../../../../shared/ladder/ladderPlace";
import type { DropSlot } from "../../../../shared/ladder/ladderPlace";
import { plc } from "../../../../shared/stores/plc.svelte";
import type { PaletteKind } from "../../../../shared/types";
import { clipElements, freshFragment } from "../../../../shared/ladder/ladderClipboard";
import { DRAG_THRESHOLD, SCROLL_EDGE, elementsText, swallowClick } from "./helpers";
import type { LadderDrag } from "./helpers";
import { Networks } from "./networks.svelte";

export class Dragging extends Networks {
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
          ids.length > 1 ? elementsText(ids.length) : `${TYPE_NAMES()[el.type]} ${address}`.trim(),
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
      label: TYPE_NAMES()[kind],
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
      if (this.put(pasted.content, slot, pasted.labels)) plc.message = t("Skopiowano w nowe miejsce");
      return;
    }
    const next = moveToSlot(rungs, drag.ids, slot);
    if (!next) return;
    this.apply(next);
    this.chosen = drag.ids;
    plc.selectRung(slot.rungId);
    plc.message = t("Przeniesiono");
  }

  protected trackPointer(down: PointerEvent, begin: () => LadderDrag) {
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
