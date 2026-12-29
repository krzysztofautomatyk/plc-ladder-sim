/** Reading and changing a visualization, all without side effects. */
import { t } from "../../shared/i18n/index.svelte";
import type { PlantPicture, PlantPlan } from "../sim7/plant";
import type { S7Said } from "../../shared/types/s7";
import library from "./library.json";
import type { Hmi, HmiItem, HmiScreen, HmiSymbol, Look, Rule } from "./types";

/** The symbols that every project has. */
export const LIBRARY = library as HmiSymbol[];
export const GRID = 10;

export const emptyHmi = (): Hmi => ({ format: 1, name: "Wizualizacja", symbols: [], screens: [] });

/** Same limits as the backend, which checks a drawing once more for an AI client. */
export const MOST = { screens: 20, items: 500, symbols: 200, rules: 40, svg: 64 * 1024, bytes: 512 * 1024, group: 64, marks: 2000 };
/** The room of one signal in a group, and of the name above it. */
export const CELL = 24;
export const HEAD = 16;

export const bytesOf = (text: string): number => new TextEncoder().encode(text).length;

const object = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const number = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

function rulesWrong(rules: unknown): boolean {
  if (rules === undefined || rules === null) return false;
  if (!Array.isArray(rules) || rules.length > MOST.rules) return true;
  return rules.some((r) => !object(r) || typeof r.when !== "string" || (r.layer !== undefined && typeof r.layer !== "string"));
}

/** Reads a visualization; says in words what is wrong with it. */
export function parseHmi(text: string): { hmi: Hmi } | { error: string } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    return { error: t("To nie jest poprawny plik JSON: {0}", e instanceof Error ? e.message : String(e)) };
  }
  if (!object(raw)) return { error: t("Wizualizacja musi być obiektem.") };
  const { screens = [], symbols = [] } = raw;
  if (!Array.isArray(screens) || !Array.isArray(symbols)) return { error: t("„screens” i „symbols” muszą być listami.") };
  if (screens.length > MOST.screens || symbols.length > MOST.symbols) return { error: t("Najwyżej {0} ekranów i {1} symboli.", MOST.screens, MOST.symbols) };
  for (const s of symbols) {
    if (!object(s) || typeof s.id !== "string" || !s.id || typeof s.svg !== "string" || !number(s.w) || !number(s.h) || s.w <= 0 || s.h <= 0) {
      return { error: t("Symbol musi mieć id, w, h i svg.") };
    }
    if (bytesOf(s.svg) > MOST.svg) return { error: t("Symbol „{0}”: rysunek jest większy niż {1} kB.", s.id, MOST.svg / 1024) };
    if (rulesWrong(s.rules)) return { error: t("Symbol „{0}”: złe reguły.", s.id) };
    if (s.params !== undefined && !(Array.isArray(s.params) && s.params.every((p) => typeof p === "string"))) return { error: t("Symbol „{0}”: „params” musi być listą nazw.", s.id) };
  }
  for (const s of screens) {
    if (!object(s) || typeof s.id !== "string" || !s.id || !number(s.width) || !number(s.height)) return { error: t("Ekran musi mieć id, width i height.") };
    if (s.width < 100 || s.height < 100 || s.width > 10_000 || s.height > 10_000) return { error: t("Ekran „{0}”: wymiary od 100 do 10000.", s.id) };
    const { items = [] } = s;
    let marks = 0;
    if (!Array.isArray(items) || items.length > MOST.items) return { error: t("Ekran „{0}”: najwyżej {1} elementów.", s.id, MOST.items) };
    for (const i of items) {
      if (!object(i) || typeof i.id !== "string" || !i.id || !number(i.x ?? 0) || !number(i.y ?? 0) || rulesWrong(i.rules)) return { error: t("Ekran „{0}”: element bez id, bez miejsca albo ze złymi regułami.", s.id) };
      if (i.points !== undefined && !(Array.isArray(i.points) && i.points.every((p) => Array.isArray(p) && number(p[0]) && number(p[1])))) return { error: t("Element „{0}”: złe punkty.", i.id) };
      if (i.with !== undefined && !(object(i.with) && Object.values(i.with).every((v) => typeof v === "string"))) return { error: t("Element „{0}”: złe parametry.", i.id) };
      if (i.kind === "signals") {
        const { signals = [] } = i;
        if (!Array.isArray(signals) || signals.length > MOST.group || signals.some((m) => !object(m) || typeof m.to !== "string" || !m.to.trim())) return { error: t("Element „{0}”: grupa ma od 1 do {1} sygnałów, a każdy z nich ma nazwę.", i.id, MOST.group) };
        if (i.columns !== undefined && !(number(i.columns) && i.columns >= 1 && i.columns <= MOST.group)) return { error: t("Element „{0}”: złe „columns”.", i.id) };
        marks += signals.length;
        if (marks > MOST.marks) return { error: t("Ekran „{0}”: najwyżej {1} sygnałów.", s.id, MOST.marks) };
      }
      i.x ??= 0;
      i.y ??= 0;
      i.kind ??= "symbol";
    }
    const twice = firstTwice(items.map((i) => (i as { id: string }).id));
    if (twice) return { error: t("Ekran „{0}”: dwa elementy mają id „{1}”.", s.id, twice) };
  }
  const twice = firstTwice(screens.map((s) => s.id)) ?? firstTwice(symbols.map((s) => s.id));
  if (twice) return { error: t("Id „{0}” jest użyte dwa razy.", twice) };
  return { hmi: { ...raw, format: 1, screens, symbols } as Hmi };
}

const firstTwice = (ids: string[]) => ids.find((id, i) => ids.indexOf(id) !== i);

/** The symbols of a project: its own come first and take the place of built-in ones. */
export function symbolsOf(hmi: Hmi | null): Map<string, HmiSymbol> {
  return new Map([...LIBRARY, ...(hmi?.symbols ?? [])].map((s) => [s.id, s]));
}

/** An id that is not taken yet: `motor_3`. */
export function freeId(stem: string, taken: Iterable<string>): string {
  const all = new Set(taken);
  const base = stem.replace(/_\d+$/, "") || "x";
  for (let n = 1; ; n += 1) if (!all.has(`${base}_${n}`)) return `${base}_${n}`;
}

// ---------------------------------------------------------------------------
// Conditions
// ---------------------------------------------------------------------------

/** A condition of a symbol with what an item puts into its places; null: one is empty. */
export function filled(when: string, given: Record<string, string> | undefined): string | null {
  let open = false;
  const text = when.replace(/\{([^{}]*)\}/g, (_, name: string) => {
    const value = given && Object.hasOwn(given, name) ? given[name]!.trim() : "";
    if (!value) open = true;
    return `(${value})`;
  });
  return open || !text.trim() ? null : text;
}

export interface LiveRule {
  layer: string;
  look: Rule;
  /** What the CPU is asked, or `@run` and the like. */
  when: string;
}

/** The rules of an item with those of its symbol before them. */
export function rulesOf(item: HmiItem, symbol: HmiSymbol | undefined): LiveRule[] {
  const own = (item.kind === "symbol" ? (symbol?.rules ?? []) : []).flatMap((r) => {
    const when = filled(r.when, item.with);
    return when === null ? [] : [{ layer: r.layer ?? "", look: r, when: when.trim() }];
  });
  const more = (item.rules ?? []).filter((r) => r.when.trim()).map((r) => ({ layer: r.layer ?? "", look: r, when: r.when.trim() }));
  return [...own, ...more];
}

export type DriveNow = NonNullable<PlantPicture["drives"][number]>;

/** What `@run` and the others say; null: not known. Without a drive they never hold. */
export function ofDrive(when: string, drive: DriveNow | null | undefined): boolean | null {
  if (drive === undefined) return false;
  if (drive === null) return null;
  if (when === "@run") return drive.state === "running" || drive.state === "stopping";
  if (when === "@ready") return drive.state === "readyToSwitchOn" || drive.state === "switchedOn";
  if (when === "@fault") return drive.state === "fault";
  if (when === "@dead") return drive.state === "dead";
  return null;
}

/** The conditions and values that the CPU has to answer for these items. */
export function asked(items: HmiItem[], symbols: Map<string, HmiSymbol>, plan: PlantPlan | null): string[] {
  const out = new Set<string>();
  for (const i of items) {
    for (const r of rulesOf(i, symbols.get(i.use ?? ""))) if (!r.when.startsWith("@")) out.add(r.when);
    if (i.kind === "value" && i.value?.trim() && !i.value.startsWith("@")) out.add(i.value.trim());
    if (i.action?.do === "toggle" && i.action.to) out.add(i.action.to);
    if (i.kind === "track") for (const s of plan?.tracks?.find((t) => t.name === i.track)?.sensors ?? []) out.add(s.to);
  }
  return [...out];
}

export interface Shown {
  /** By layer; the empty one is the whole item. */
  looks: Map<string, Look>;
  /** Conditions that nobody can answer. */
  unknown: string[];
}

/** How an item looks now: all rules whose condition holds, the last one wins. */
export function shownOf(rules: LiveRule[], said: (when: string) => S7Said | undefined, drive: DriveNow | null | undefined): Shown {
  const looks = new Map<string, Look>();
  const unknown: string[] = [];
  for (const { layer, look, when } of rules) {
    let holds: boolean | null;
    if (when.startsWith("@")) holds = ofDrive(when, drive);
    else {
      const now = said(when);
      holds = !now || now.error ? null : now.holds;
    }
    if (holds === null) unknown.push(when);
    if (!holds) continue;
    const { layer: _, when: __, ...change } = look;
    const given = Object.fromEntries(Object.entries(change).filter(([, v]) => v !== undefined && v !== null && v !== ""));
    looks.set(layer, { ...looks.get(layer), ...given });
  }
  return { looks, unknown };
}

const COLOR = /^(#[\da-f]{3,8}|[a-z]{3,30}|(rgb|hsl)a?\([\d\s.,%]+\))$/i;
/** A colour as SVG knows it; nothing else gets into a style. */
export const colorOf = (text: string | undefined): string | undefined => (text && COLOR.test(text.trim()) ? text.trim() : undefined);

/** A value of the CPU as it is written on a screen. */
export function written(value: string, decimals: number | undefined): string {
  const n = Number(value);
  if (!value.trim() || !Number.isFinite(n) || decimals === undefined || decimals === null) return value;
  return n.toFixed(Math.min(6, Math.max(0, decimals))).replace(".", ",");
}

// ---------------------------------------------------------------------------
// Places
// ---------------------------------------------------------------------------

type Point = [number, number];

/** A place on a line of points, 0 is its beginning and 1 its end. */
export function along(points: Point[], share: number): { x: number; y: number; angle: number } {
  const legs = points.slice(1).map((p, i) => Math.hypot(p[0] - points[i]![0], p[1] - points[i]![1]));
  let left = Math.min(1, Math.max(0, share)) * legs.reduce((a, b) => a + b, 0);
  for (let i = 0; i < legs.length; i += 1) {
    const [a, b, leg] = [points[i]!, points[i + 1]!, legs[i]!];
    if (left <= leg || i === legs.length - 1) {
      const t = leg ? Math.min(1, left / leg) : 0;
      return { x: a[0] + (b[0] - a[0]) * t, y: a[1] + (b[1] - a[1]) * t, angle: (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI };
    }
    left -= leg;
  }
  return { x: points[0]?.[0] ?? 0, y: points[0]?.[1] ?? 0, angle: 0 };
}

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export function boxOf(item: HmiItem, symbols: Map<string, HmiSymbol>): Box {
  if (item.kind === "track" && item.points?.length) {
    const [xs, ys] = [item.points.map((p) => p[0]), item.points.map((p) => p[1])];
    const pad = (item.width ?? 8) / 2 + 4;
    const [x, y] = [Math.min(...xs) - pad, Math.min(...ys) - pad];
    return { x: item.x + x, y: item.y + y, w: Math.max(...xs) + pad - x, h: Math.max(...ys) + pad - y };
  }
  if (item.kind === "symbol") {
    const s = symbols.get(item.use ?? "");
    return { x: item.x, y: item.y, w: item.w ?? s?.w ?? 40, h: item.h ?? s?.h ?? 40 };
  }
  if (item.kind === "signals") {
    const wide = columnsOf(item);
    return { x: item.x, y: item.y, w: wide * CELL, h: HEAD + Math.max(1, Math.ceil((item.signals?.length ?? 0) / wide)) * CELL };
  }
  // Text has no size of its own: this is good enough to take hold of it.
  const size = item.size ?? 14;
  const text = item.kind === "text" ? (item.text ?? "") : `0000,0 ${item.unit ?? ""}`;
  const lines = text.split("\n");
  const w = Math.max(12, ...lines.map((l) => l.length * size * 0.58));
  const left = item.align === "middle" ? w / 2 : item.align === "end" ? w : 0;
  return { x: item.x - left, y: item.y - size, w, h: size * (0.35 + 1.2 * lines.length) };
}

/** How many signals of a group stand side by side. */
export const columnsOf = (item: HmiItem): number => Math.max(1, item.columns ?? Math.min(8, item.signals?.length ?? 1));

export const snap = (n: number, free = false) => (free ? Math.round(n) : Math.round(n / GRID) * GRID);

/** The handles around an item: which sides each of them moves. */
export const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as const;
export type Handle = (typeof HANDLES)[number];

/** A box whose handle was pulled by so much; `ratio` keeps its shape. */
export function resized(box: Box, handle: Handle, dx: number, dy: number, ratio: boolean, free: boolean): Box {
  const least = 4;
  const right = box.x + box.w;
  const bottom = box.y + box.h;
  let [x1, y1, x2, y2] = [box.x, box.y, right, bottom];
  if (handle.includes("w")) x1 = Math.min(right - least, snap(box.x + dx, free));
  if (handle.includes("e")) x2 = Math.max(box.x + least, snap(right + dx, free));
  if (handle.includes("n")) y1 = Math.min(bottom - least, snap(box.y + dy, free));
  if (handle.includes("s")) y2 = Math.max(box.y + least, snap(bottom + dy, free));
  let [w, h] = [x2 - x1, y2 - y1];
  if (ratio && box.w && box.h) {
    const scale = handle === "n" || handle === "s" ? h / box.h : handle === "e" || handle === "w" ? w / box.w : Math.max(w / box.w, h / box.h);
    [w, h] = [box.w * scale, box.h * scale];
    if (handle.includes("w")) x1 = right - w;
    if (handle.includes("n")) y1 = bottom - h;
  }
  return { x: x1, y: y1, w, h };
}

/** The same for an item that is turned: the opposite side stays where one sees it. */
export function resizedTurned(box: Box, turn: number, handle: Handle, dx: number, dy: number, ratio: boolean, free: boolean): Box {
  if (!turn) return resized(box, handle, dx, dy, ratio, free);
  const [cos, sin] = [Math.cos((turn * Math.PI) / 180), Math.sin((turn * Math.PI) / 180)];
  const next = resized(box, handle, dx * cos + dy * sin, dy * cos - dx * sin, ratio, free);
  const fixed = (b: Box) => {
    const [cx, cy] = [b.x + b.w / 2, b.y + b.h / 2];
    const px = handle.includes("w") ? b.w / 2 : handle.includes("e") ? -b.w / 2 : 0;
    const py = handle.includes("n") ? b.h / 2 : handle.includes("s") ? -b.h / 2 : 0;
    return [cx + px * cos - py * sin, cy + px * sin + py * cos] as const;
  };
  const [was, now] = [fixed(box), fixed(next)];
  return { ...next, x: Math.round(next.x + was[0] - now[0]), y: Math.round(next.y + was[1] - now[1]) };
}

// ---------------------------------------------------------------------------
// Changes
// ---------------------------------------------------------------------------

export function withScreen(hmi: Hmi, id: string, change: (s: HmiScreen) => HmiScreen): Hmi {
  return { ...hmi, screens: (hmi.screens ?? []).map((s) => (s.id === id ? change(s) : s)) };
}

export function withItems(hmi: Hmi, screen: string, change: (items: HmiItem[]) => HmiItem[]): Hmi {
  return withScreen(hmi, screen, (s) => ({ ...s, items: change(s.items ?? []) }));
}

/** Puts a symbol of the project in place, or a changed copy of a built-in one. */
export function withSymbol(hmi: Hmi, symbol: HmiSymbol): Hmi {
  const all = hmi.symbols ?? [];
  const there = all.some((s) => s.id === symbol.id);
  return { ...hmi, symbols: there ? all.map((s) => (s.id === symbol.id ? symbol : s)) : [...all, symbol] };
}

/** How many items show a symbol, on all screens. */
export const usedBy = (hmi: Hmi, symbol: string): number =>
  (hmi.screens ?? []).reduce((n, s) => n + (s.items ?? []).filter((i) => i.kind === "symbol" && i.use === symbol).length, 0);

/** Copies of items with ids of their own, moved a little so that one sees them. */
export function copies(items: HmiItem[], taken: HmiItem[], by = 2 * GRID): HmiItem[] {
  const ids = new Set(taken.map((i) => i.id));
  return items.map((i) => {
    const id = freeId(i.id, ids);
    ids.add(id);
    return { ...i, id, x: i.x + by, y: i.y + by };
  });
}

/** Brings items to the front or the back: what comes later is drawn above. */
export function ordered(items: HmiItem[], chosen: Set<string>, front: boolean): HmiItem[] {
  const some = items.filter((i) => chosen.has(i.id));
  const rest = items.filter((i) => !chosen.has(i.id));
  return front ? [...rest, ...some] : [...some, ...rest];
}

export type Side = "left" | "center" | "right" | "top" | "middle" | "bottom";

export function aligned(items: HmiItem[], chosen: Set<string>, side: Side, symbols: Map<string, HmiSymbol>): HmiItem[] {
  const boxes = items.filter((i) => chosen.has(i.id)).map((i) => boxOf(i, symbols));
  if (boxes.length < 2) return items;
  const [x1, y1] = [Math.min(...boxes.map((b) => b.x)), Math.min(...boxes.map((b) => b.y))];
  const [x2, y2] = [Math.max(...boxes.map((b) => b.x + b.w)), Math.max(...boxes.map((b) => b.y + b.h))];
  return items.map((i) => {
    if (!chosen.has(i.id)) return i;
    const b = boxOf(i, symbols);
    const dx = { left: x1 - b.x, right: x2 - b.x - b.w, center: (x1 + x2 - b.w) / 2 - b.x, top: 0, middle: 0, bottom: 0 }[side];
    const dy = { top: y1 - b.y, bottom: y2 - b.y - b.h, middle: (y1 + y2 - b.h) / 2 - b.y, left: 0, center: 0, right: 0 }[side];
    return { ...i, x: Math.round(i.x + dx), y: Math.round(i.y + dy) };
  });
}

/** Without keys that say nothing, so that the saved text stays small. */
export function tidy<T extends object>(one: T): T {
  return Object.fromEntries(Object.entries(one).filter(([, v]) => v !== undefined && v !== null && v !== "" && v !== false && !(Array.isArray(v) && !v.length))) as T;
}

// ---------------------------------------------------------------------------
// The file that a colleague gets
// ---------------------------------------------------------------------------

/** Setup and visualization without the program: for the same program in another project. */
export function sceneFile(texts: { plant: string; hmi: string }): string {
  const read = (text: string): unknown => (text ? JSON.parse(text) : null);
  const hmi = read(texts.hmi) as Hmi | null;
  // An older application does not know groups of signals and says so instead of a riddle.
  const version = hmi?.screens?.some((s) => s.items?.some((i) => i.kind === "signals")) ? 2 : 1;
  return JSON.stringify({ schema: "plc-scene", version, plant: read(texts.plant), hmi }, null, 2);
}

export type SceneFile = { plant: string | null; hmi: string | null } | { error: string };

/** Reads such a file; null: that part is not in it. `plan` checks the plant. */
export function readSceneFile(text: string, plan: (text: string) => { error: string } | object): SceneFile {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { error: t("To nie jest poprawny plik JSON.") };
  }
  if (!object(raw) || raw.schema !== "plc-scene") return { error: t("To nie jest plik z wizualizacją i sygnałami (plc-scene).") };
  if (raw.version !== 1 && raw.version !== 2) return { error: t("Plik pochodzi z nowszej wersji aplikacji.") };
  const out = { plant: raw.plant ? JSON.stringify(raw.plant) : null, hmi: raw.hmi ? JSON.stringify(raw.hmi) : null };
  if (out.plant) {
    const found = plan(out.plant);
    if ("error" in found) return { error: String(found.error) };
  }
  if (out.hmi) {
    const found = parseHmi(out.hmi);
    if ("error" in found) return found;
  }
  return out.plant || out.hmi ? out : { error: t("Plik jest pusty.") };
}
