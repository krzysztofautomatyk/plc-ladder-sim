/** The simulated CPU in the window: its state, the values on the screen and the watch list. */
import { SvelteMap } from "svelte/reactivity";
import { api } from "../../shared/lib/api";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { sortValues } from "./live";
import type { S7Action, S7Live, S7Note, S7Probe, S7Reading, S7Status } from "./types";
import { errorText } from "./words";

const EVERY = 250;
/** The most names that one reading asks for. */
const MOST = 4000;
/** So many values of a watched variable make its curve. */
const CURVE = 240;
const LIST = "s7-watch:";
const NO_LIVE: S7Live = { ways: [], chosen: 0, values: [] };

class S7Store {
  status = $state.raw<S7Status | null>(null);
  notes = $state.raw<S7Note[]>([]);
  busy = $state(false);
  readonly values = new SvelteMap<string, S7Reading | null>();
  /** Variables that the user has put on the list, for this project. */
  list = $state.raw<string[]>([]);
  curves = $state.raw<Record<string, number[]>>({});

  /** The block on the screen, and in which of its calls it is looked at. */
  private item = 0;
  way = $state(0);
  live = $state.raw<S7Live>(NO_LIVE);
  private probes = $state.raw<S7Probe[]>([]);
  readonly nets = $derived(sortValues(this.probes, this.live.values));

  private wanted = new Map<object, string[]>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private asking = false;
  private listOf = "";

  /** The open import is the one that runs. */
  readonly on = $derived(!!this.status && this.status.state !== "empty" && this.status.mirror === mirror.id);
  readonly running = $derived(this.on && this.status?.state === "run");
  readonly instance = $derived(this.live.ways[this.live.chosen]?.instance ?? "");

  private take(status: S7Status | null | undefined) {
    if (status) this.status = status;
  }

  private refuse(error: string | null | undefined) {
    plc.message = errorText(error);
  }

  async load() {
    if (this.busy) return;
    this.busy = true;
    this.values.clear();
    this.curves = {};
    const res = await api.s7Load(mirror.id, 0);
    this.busy = false;
    if (!res.ok) return this.refuse(res.error);
    this.take(res.data);
    // A big program needs its time: a longer cycle keeps the clock true.
    if (res.data && res.data.blocks > 150) this.take((await api.s7Settings(20, 1)).data);
    const notes = await api.s7Notes();
    this.notes = notes.data ?? [];
    this.readList();
    const { item } = this;
    this.item = 0;
    if (item) void this.look(item);
    this.beat();
  }

  /** After a reload of the window the CPU still runs. */
  async meet() {
    const res = await api.s7Status();
    if (!res.ok || !res.data || res.data.state === "empty") return;
    this.take(res.data);
    this.notes = (await api.s7Notes()).data ?? [];
    this.readList();
    this.beat();
  }

  async unload() {
    await api.s7Unload();
    this.status = null;
    this.notes = [];
    this.live = NO_LIVE;
    this.values.clear();
  }

  async control(action: S7Action) {
    const res = await api.s7Control(action);
    if (!res.ok) return this.refuse(res.error);
    this.take(res.data);
    if (action === "cold" || action === "warm" || action === "restore") this.curves = {};
    this.beat();
  }

  async settings(cycleMs: number, speed: number) {
    const res = await api.s7Settings(cycleMs, speed);
    if (res.ok) this.take(res.data);
    else this.refuse(res.error);
  }

  async write(name: string, value: string): Promise<boolean> {
    const held = this.values.get(name)?.forced;
    // A forced variable would go back at once.
    const res = held ? await api.s7Force(name, value) : await api.s7Write(name, value);
    if (!res.ok) this.refuse(res.error);
    this.beat();
    return res.ok;
  }

  async force(name: string, value: string | null) {
    const res = await api.s7Force(name, value);
    if (res.ok) this.take(res.data);
    else this.refuse(res.error);
    this.beat();
  }

  async releaseAll() {
    const res = await api.s7ReleaseAll();
    if (res.ok) this.take(res.data);
    this.beat();
  }

  // -- what is on the screen ----------------------------------------------------

  /** Asks for the values of these variables until the returned function is called. */
  want(names: string[]): () => void {
    const key = {};
    this.wanted.set(key, names.filter(Boolean));
    this.beat();
    return () => this.wanted.delete(key);
  }

  value(name: string): S7Reading | null {
    return (name && this.values.get(name)) || null;
  }

  /** Follows the block that is on the screen; 0 is none. */
  async look(item: number) {
    if (this.item === item) return;
    this.item = item;
    this.way = 0;
    this.live = NO_LIVE;
    this.probes = [];
    if (!this.on) return;
    if (!item) return void (await api.s7Live(null, 0));
    const res = await api.s7Probes(item);
    if (this.item === item && res.ok) this.probes = res.data ?? [];
    this.beat();
  }

  /** The block is not on the screen any more, unless another one has taken its place. */
  leave(item: number) {
    if (this.item === item) void this.look(0);
  }

  private beat() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.ask(), 0);
  }

  private async ask() {
    if (this.asking) return;
    this.asking = true;
    try {
      const { item, way } = this;
      const names = [...new Set([...[...this.wanted.values()].flat(), ...this.list])].slice(0, MOST);
      const [status, values, live] = await Promise.all([
        api.s7Status(),
        this.on && names.length ? api.s7Read(names) : null,
        this.on && item ? api.s7Live(item, way) : null,
      ]);
      if (status.ok) this.take(status.data);
      if (values?.ok && values.data) {
        values.data.forEach((v, i) => {
          const name = names[i]!;
          const old = this.values.get(name);
          // Only what has changed is drawn again.
          if (old === undefined || old?.value !== v?.value || old?.forced !== v?.forced) this.values.set(name, v);
        });
        this.record();
      }
      if (live?.ok && live.data && this.item === item) this.live = live.data;
    } finally {
      this.asking = false;
    }
    clearTimeout(this.timer);
    const quiet = !this.on || document.visibilityState === "hidden";
    if (this.status && this.status.state !== "empty") this.timer = setTimeout(() => void this.ask(), quiet ? 2000 : EVERY);
  }

  // -- the watch list -------------------------------------------------------------

  private readList() {
    this.listOf = `${LIST}${plc.projectName}`;
    try {
      const kept: unknown = JSON.parse(localStorage.getItem(this.listOf) ?? "[]");
      this.list = Array.isArray(kept) ? kept.filter((n): n is string => typeof n === "string") : [];
    } catch {
      this.list = [];
    }
  }

  private keepList(list: string[]) {
    this.list = list;
    try {
      localStorage.setItem(this.listOf, JSON.stringify(list));
    } catch {
      // The list stays until the window closes.
    }
  }

  async add(name: string): Promise<boolean> {
    const wanted = name.trim();
    if (!wanted || this.list.includes(wanted)) return !!wanted;
    const res = await api.s7Read([wanted]);
    if (!res.ok || !res.data?.[0]) {
      this.refuse(res.ok ? `S7_NO_VARIABLE: ${wanted}` : res.error);
      return false;
    }
    this.values.set(wanted, res.data[0]);
    this.keepList([...this.list, wanted]);
    return true;
  }

  remove(name: string) {
    this.keepList(this.list.filter((n) => n !== name));
    const { [name]: _, ...rest } = this.curves;
    this.curves = rest;
  }

  private record() {
    if (this.status?.state !== "run" || !this.list.length) return;
    const next: Record<string, number[]> = {};
    for (const name of this.list) {
      const text = this.values.get(name)?.value ?? "";
      const n = numberOf(text);
      if (n !== null) next[name] = [...(this.curves[name] ?? []), n].slice(-CURVE);
    }
    this.curves = next;
  }
}

/** A value as a point of a curve; a text has none. */
export function numberOf(text: string): number | null {
  if (text === "TRUE") return 1;
  if (text === "FALSE") return 0;
  if (/^16#[\dA-F]+$/i.test(text)) return parseInt(text.slice(3), 16);
  const time = text.match(/^L?S?5?T#(-?)([\d_a-z]+)$/);
  if (time) {
    const units: Record<string, number> = { d: 86_400_000, h: 3_600_000, m: 60_000, s: 1000, ms: 1, us: 0.001, ns: 0.000001 };
    let sum = 0;
    for (const [, n, unit] of time[2]!.matchAll(/(\d+)([a-z]+)/g)) sum += Number(n) * (units[unit!] ?? 0);
    return time[1] ? -sum : sum;
  }
  const n = Number(text);
  return text.trim() && Number.isFinite(n) ? n : null;
}

export const s7 = new S7Store();
