/** What goes to the printer or into a PDF file: one block, a group, or the program in parts. */
import { mirror } from "../mirror.svelte";
import type { MirrorItem } from "../../../shared/types/mirror";

/** Blocks for one print; more of them would take minutes to lay out. */
export const PART = 120;

const ORDER = ["OB", "FB", "FC", "GlobalDB", "InstanceDB", "ArrayDB"];

export function printable(items: Iterable<MirrorItem>, data: boolean): MirrorItem[] {
  return [...items]
    .filter((i) => i.kind === "block" && !i.error && (data || !i.class?.endsWith("DB")))
    .sort((a, b) => ORDER.indexOf(a.class ?? "") - ORDER.indexOf(b.class ?? "") || a.number - b.number);
}

class Printing {
  asking = $state(false);
  items = $state.raw<MirrorItem[]>([]);
  face = $state(true);
  loaded = $state(0);
  total = $state(0);
  private stopped = false;

  stop() {
    this.stopped = true;
    this.total = 0;
  }

  /** Loads the blocks, puts them on paper and asks the system where to print them. */
  async run(items: MirrorItem[], face: boolean, ready: () => Promise<void>) {
    this.stopped = false;
    this.face = face;
    this.loaded = 0;
    this.total = items.length;
    for (let at = 0; at < items.length && !this.stopped; at += 8) {
      const some = items.slice(at, at + 8);
      await Promise.all(some.map((i) => mirror.load(i.id)));
      this.loaded += some.length;
    }
    if (this.stopped) return;
    this.items = items;
    await ready();
    const root = document.documentElement;
    const theme = root.dataset.theme;
    root.dataset.theme = "light";
    const after = () => {
      if (theme === undefined) delete root.dataset.theme;
      else root.dataset.theme = theme;
      this.items = [];
      this.total = 0;
    };
    window.addEventListener("afterprint", after, { once: true });
    window.print();
  }
}

export const printing = new Printing();
