/** Dragging with the pointer between the instructions, the project tree, the interface and the networks. */
import { scrollerOf } from "../../../shared/lib/scroller";
import type { Instruction } from "../model/instructions";

export type Load =
  | { kind: "instruction"; what: Instruction }
  /** A block of the project, to be called. */
  | { kind: "block"; id: number }
  | { kind: "parts"; sheet: string; ids: ReadonlySet<number> }
  /** The end of a line, from an output or an open branch. */
  | { kind: "wire"; sheet: string; from: number; pin: string }
  /** A step or transition of a sequence, and the end of a line that leads on. */
  | { kind: "step"; key: string }
  | { kind: "way"; from: string }
  | { kind: "operand"; text: string; /** Its place in the interface, to put it in another order. */ member?: string }
  | { kind: "network"; id: number };

/** Something that takes what is dragged. */
export interface Target {
  /** Shows where it would go; false when there is no place for it. */
  over: (load: Load, x: number, y: number) => boolean;
  leave: () => void;
  drop: (load: Load, copy: boolean) => void;
}

/** So far the pointer moves before a click becomes a drag. */
const START = 5;

class Drag {
  load = $state.raw<Load | null>(null);
  label = $state("");
  x = $state(0);
  y = $state(0);
  allowed = $state(false);
  private targets = new Map<Element, Target>();
  private now: Target | null = null;
  /** The click that ends a drag means nothing. */
  justNow = false;

  /** An action for elements that take something. */
  take = (el: Element, target: Target) => {
    this.targets.set(el, target);
    return { destroy: () => void this.targets.delete(el) };
  };

  /** Begins with a press; it becomes a drag when the pointer moves. */
  press(e: PointerEvent, load: Load, label: string) {
    if (e.button !== 0) return;
    const from = [e.clientX, e.clientY] as const;
    const move = (m: PointerEvent) => {
      if (!this.load && Math.hypot(m.clientX - from[0], m.clientY - from[1]) < START) return;
      if (!this.load) {
        this.load = load;
        this.label = label;
        getSelection()?.removeAllRanges();
      }
      m.preventDefault();
      this.at(m.clientX, m.clientY);
    };
    const end = (m: PointerEvent | null) => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", end);
      removeEventListener("pointercancel", cancel);
      removeEventListener("keydown", key, true);
      const { now } = this;
      const had = this.load;
      this.load = null;
      this.now = null;
      if (!had) return;
      this.justNow = true;
      setTimeout(() => (this.justNow = false));
      now?.leave();
      if (m && now && this.allowed) now.drop(had, m.ctrlKey || m.altKey || m.metaKey);
      this.allowed = false;
    };
    const cancel = () => end(null);
    const key = (k: KeyboardEvent) => {
      if (k.key !== "Escape" || !this.load) return;
      k.preventDefault();
      k.stopPropagation();
      cancel();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", end);
    addEventListener("pointercancel", cancel);
    addEventListener("keydown", key, true);
  }

  private at(x: number, y: number) {
    this.x = x;
    this.y = y;
    let el: Element | null = document.elementFromPoint(x, y);
    // Near the edge the page goes on.
    const page = el && scrollerOf(el);
    if (page) {
      const box = page.getBoundingClientRect();
      if (y < box.top + 40) page.scrollTop -= 14;
      else if (y > box.bottom - 40) page.scrollTop += 14;
    }
    // What is inside comes first; when it has no place for it, what is around it is asked.
    let next: Target | null = null;
    for (; el && !next; el = el.parentElement) {
      const target = this.targets.get(el);
      if (target?.over(this.load!, x, y)) next = target;
    }
    if (next !== this.now) this.now?.leave();
    this.now = next;
    this.allowed = !!next;
    if (next) next.over(this.load!, x, y);
  }
}

export const drag = new Drag();
