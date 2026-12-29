/** The visualization of the open project and what is chosen in it. */
import { t } from "../../../shared/i18n/index.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import { scene } from "../../sim7/scene.svelte";
import { s7 } from "../../sim7/s7.svelte";
import {
  aligned,
  bytesOf,
  copies,
  emptyHmi,
  freeId,
  GRID,
  MOST,
  ordered,
  parseHmi,
  symbolsOf,
  tidy,
  withItems,
  withScreen,
  withSymbol,
  type Side,
} from "../hmi";
import type { Hmi, HmiItem, HmiScreen, HmiSymbol } from "../types";

let board: HmiItem[] = [];

/** What the user changes by hand is theirs, and no proposal any more. */
function approvedBy(old: HmiItem[], now: HmiItem[]): HmiItem[] {
  const same = new Set(old);
  return now.map((i) => (i.proposed && !same.has(i) ? { ...i, proposed: undefined } : i));
}

class Editor {
  private readonly parsed = $derived(scene.texts.hmi ? parseHmi(scene.texts.hmi) : { hmi: emptyHmi() });
  readonly hmi = $derived<Hmi>("hmi" in this.parsed ? this.parsed.hmi : emptyHmi());
  /** The saved text cannot be read; it stays until the user replaces it. */
  readonly error = $derived("error" in this.parsed ? this.parsed.error : "");
  readonly symbols = $derived(symbolsOf(this.hmi));
  readonly screens = $derived(this.hmi.screens ?? []);

  editing = $state(false);
  /** 0 fits the screen into the window. */
  zoom = $state(0);
  /** The drawing on the page, for what is dropped onto it. */
  svg: SVGSVGElement | null = null;
  private wanted = $state("");
  readonly screen = $derived<HmiScreen | null>(this.screens.find((s) => s.id === this.wanted) ?? this.screens[0] ?? null);
  /** Places while something is dragged; saved when it is let go. */
  draft = $state.raw<HmiItem[] | null>(null);
  readonly items = $derived(this.draft ?? this.screen?.items ?? []);
  private picked = $state.raw<string[]>([]);
  readonly chosen = $derived(new Set(this.picked.filter((id) => this.items.some((i) => i.id === id))));
  readonly one = $derived(this.chosen.size === 1 ? (this.items.find((i) => this.chosen.has(i.id)) ?? null) : null);

  open(id: string) {
    this.wanted = id;
    this.picked = [];
    this.draft = null;
  }

  pick(ids: Iterable<string>) {
    this.picked = [...ids];
  }

  // -- changes ---------------------------------------------------------------------

  save(hmi: Hmi, kind = "") {
    if (this.error) return;
    const text = JSON.stringify(hmi);
    if (bytesOf(text) > MOST.bytes) {
      plc.problem = t("Nie zapisano: wizualizacja miałaby ponad {0} kB. Uprość rysunki symboli.", MOST.bytes / 1024);
      return;
    }
    // What could not be read again must not get into the project.
    const read = parseHmi(text);
    if ("error" in read) {
      plc.problem = t("Nie zapisano zmiany: {0}", read.error);
      return;
    }
    void scene.set({ plant: scene.texts.plant, hmi: text }, kind);
  }

  /** Changes the items of the open screen. */
  change(change: (items: HmiItem[]) => HmiItem[], kind = "") {
    const { screen } = this;
    if (screen) this.save(withItems(this.hmi, screen.id, (old) => approvedBy(old, change(old))), kind);
  }

  /** Changes one item; the same field typed in a row is one step of the history. */
  set(id: string, more: Partial<HmiItem>) {
    this.change((items) => items.map((i) => (i.id === id ? { ...tidy({ ...i, ...more }), x: more.x ?? i.x, y: more.y ?? i.y } : i)), `${id}:${Object.keys(more).join()}`);
  }

  /** Approves groups that the map or an AI client has placed: these, or all on every screen. */
  approve(ids?: Set<string>) {
    const one = (i: HmiItem): HmiItem => (i.proposed && (!ids || ids.has(i.id)) ? { ...i, proposed: undefined } : i);
    const { screen } = this;
    this.save({ ...this.hmi, screens: this.screens.map((s) => (ids && s !== screen ? s : { ...s, items: (s.items ?? []).map(one) })) });
  }

  /** The place on the drawing under the pointer; null: it is somewhere else. */
  placeAt(x: number, y: number): [number, number] | null {
    const m = this.svg?.getScreenCTM()?.inverse();
    const box = this.svg?.parentElement?.getBoundingClientRect();
    if (!m || !box || !this.screen || x < box.left || x > box.right || y < box.top || y > box.bottom) return null;
    const at: [number, number] = [x * m.a + y * m.c + m.e, x * m.b + y * m.d + m.f];
    return at[0] >= 0 && at[1] >= 0 && at[0] <= this.screen.width && at[1] <= this.screen.height ? at : null;
  }

  setScreen(more: Partial<HmiScreen>) {
    const { screen } = this;
    if (screen) this.save(withScreen(this.hmi, screen.id, (s) => ({ ...s, ...more })), `screen:${Object.keys(more).join()}`);
  }

  addScreen(name: string) {
    const id = freeId("ekran", this.screens.map((s) => s.id));
    this.save({ ...this.hmi, screens: [...this.screens, { id, name, width: 1600, height: 900, items: [] }] });
    this.open(id);
  }

  removeScreen() {
    const { screen } = this;
    if (screen) this.save({ ...this.hmi, screens: this.screens.filter((s) => s.id !== screen.id) });
  }

  add(item: Omit<HmiItem, "id">, stem: string) {
    if (!this.screen) this.addScreen("Linia");
    const taken = this.screen?.items ?? [];
    const id = freeId(stem, taken.map((i) => i.id));
    // Not exactly above one that was added just now.
    let { x, y } = item;
    while (taken.some((i) => i.x === x && i.y === y)) [x, y] = [x + 2 * GRID, y + 2 * GRID];
    this.change((items) => [...items, { ...item, x, y, id }]);
    this.pick([id]);
  }

  remove() {
    const { chosen } = this;
    if (chosen.size) this.change((items) => items.filter((i) => !chosen.has(i.id)));
  }

  move(dx: number, dy: number) {
    const { chosen } = this;
    if (chosen.size) this.change((items) => items.map((i) => (chosen.has(i.id) ? { ...i, x: i.x + dx, y: i.y + dy } : i)), `move:${[...chosen].join()}`);
  }

  order(front: boolean) {
    const { chosen } = this;
    this.change((items) => ordered(items, chosen, front));
  }

  align(side: Side) {
    const { chosen, symbols } = this;
    this.change((items) => aligned(items, chosen, side, symbols));
  }

  copy() {
    if (this.chosen.size) board = this.items.filter((i) => this.chosen.has(i.id));
  }

  paste(from: HmiItem[] = board) {
    if (!from.length || !this.screen) return;
    const fresh = copies(from, this.screen.items ?? []);
    this.change((items) => [...items, ...fresh]);
    this.pick(fresh.map((i) => i.id));
    board = from === board ? fresh : board;
  }

  duplicate() {
    this.paste(this.items.filter((i) => this.chosen.has(i.id)));
  }

  // -- symbols ----------------------------------------------------------------------

  saveSymbol(symbol: HmiSymbol) {
    this.save(withSymbol(this.hmi, symbol));
  }

  /** A copy of a symbol of its own, for one item only. */
  ownSymbol(item: HmiItem): HmiSymbol | null {
    const symbol = this.symbols.get(item.use ?? "");
    const { screen } = this;
    if (!symbol || !screen) return null;
    const copy = { ...symbol, id: freeId(symbol.id, this.symbols.keys()), name: `${symbol.name || symbol.id} (${item.label || item.name || item.id})` };
    this.save(withItems(withSymbol(this.hmi, copy), screen.id, (items) => items.map((i) => (i.id === item.id ? { ...i, use: copy.id } : i))));
    return copy;
  }

  /** Takes a symbol of the project away; a built-in one of the same name is there again. */
  removeSymbol(id: string) {
    this.save({ ...this.hmi, symbols: (this.hmi.symbols ?? []).filter((s) => s.id !== id) });
  }

  /** Whether the project runs, so that the picture is alive. */
  readonly live = $derived(s7.on);
}

export const editor = new Editor();
