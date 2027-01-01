/** The simulated CPU in the window: its state, the values on the screen and the watch list. */
import { t } from "../../shared/i18n/index.svelte";
import { SvelteMap } from "svelte/reactivity";
import { api } from "../../shared/ipc/api";
import { keepMeta, readMeta } from "../../shared/stores/mainMeta";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { readWatch, WATCH, type Sliders } from "./watchList";
import { scene } from "./scene.svelte";
import { sortValues } from "./live";
import { parsePlan, type PlantPicture, type PlantPlan, type PlantProblem } from "./plant";
import type {
  S7Action,
  S7Change,
  S7Live,
  S7Note,
  S7Point,
  S7Probe,
  S7Reading,
  S7Said,
  S7Status,
} from "../../shared/types/s7";
import { errorText } from "./words";

const EVERY = 250;
/** The most names that one reading asks for. */
const MOST = 4000;
/** The most conditions that one reading asks for. */
const ASKED = 2000;
/** A button is held so long at least, so that the program sees it. */
const HOLD = 200;
const NO_LIVE: S7Live = { ways: [], chosen: 0, values: [] };

class S7Store {
  status = $state.raw<S7Status | null>(null);
  notes = $state.raw<S7Note[]>([]);
  busy = $state(false);
  readonly values = new SvelteMap<string, S7Reading | null>();
  private readonly watch = $derived(readWatch(readMeta(WATCH)));
  /** Variables that the user has put on the list; it is saved with the project. */
  readonly list = $derived(this.watch.list);
  /** Variables of the list with a slider, and its range. */
  readonly sliders = $derived(this.watch.sliders);
  curves = $state.raw<Record<string, S7Point[]>>({});

  /** The machines around the CPU; they are saved with the project. */
  readonly plan = $derived.by<PlantPlan | null>(() => {
    const found = parsePlan(scene.texts.plant || "null");
    return "plan" in found ? found.plan : null;
  });
  problems = $state.raw<PlantProblem[]>([]);
  picture = $state.raw<PlantPicture | null>(null);
  private drawn = 0;

  /** The block on the screen, and in which of its calls it is looked at. */
  private item = 0;
  way = $state(0);
  live = $state.raw<S7Live>(NO_LIVE);
  private probes = $state.raw<S7Probe[]>([]);
  readonly nets = $derived(sortValues(this.probes, this.live.values));

  /** What the conditions of the visualization and of the check list say. */
  readonly said = new SvelteMap<string, S7Said>();
  private conditions = new Map<object, { texts: string[]; why: boolean }>();
  /** Buttons that are held, and since when. */
  private pressed = new Map<string, { since: number; back: string }>();
  private wanted = new Map<object, string[]>();
  /** So many names and conditions are too many for one reading and stay without a value. */
  cut = $state(0);
  private timer: ReturnType<typeof setTimeout> | undefined;
  private asking = false;

  /** The open import is the one that runs. */
  private readonly here = $derived(!!this.status && this.status.state !== "empty" && this.status.mirror === mirror.id);
  /** The CPU of the import that is loaded, or -1. */
  readonly cpu = $derived(!this.here ? -1 : mirror.cpuNames.length < 2 ? 0 : mirror.cpuNames.indexOf(this.status!.cpu));
  /** The CPU that is looked at is the one that runs: another one of the project has other variables. */
  readonly on = $derived(this.here && this.cpu === mirror.cpu);
  readonly running = $derived(this.on && this.status?.state === "run");
  /** It has a state that a changed program can take over. */
  readonly online = $derived(this.here && (this.status?.state === "run" || this.status?.state === "pause"));
  readonly instance = $derived(this.live.ways[this.live.chosen]?.instance ?? "");

  private take(status: S7Status | null | undefined) {
    if (status) this.status = status;
  }

  refuse(error: string | null | undefined) {
    plc.problem = errorText(error);
  }

  async load(cpu = mirror.cpu) {
    if (this.busy) return;
    this.busy = true;
    this.values.clear();
    this.said.clear();
    this.launched = null;
    this.curves = {};
    const res = await api.s7Load(mirror.id, cpu);
    this.busy = false;
    if (!res.ok) return this.refuse(res.error);
    this.take(res.data);
    // A big program needs its time: a longer cycle keeps the clock true.
    if (res.data && res.data.blocks > 150) this.take((await api.s7Settings(20, 1)).data);
    const notes = await api.s7Notes();
    this.notes = notes.data ?? [];
    await this.build();
    this.openList();
    const { item } = this;
    this.item = 0;
    if (item) void this.look(item);
    this.beat();
  }

  /** A changed program goes into the CPU, which goes on if it has run. */
  async reload(run: boolean, cpu = mirror.cpu) {
    const { status } = this;
    await this.load(cpu);
    if (status && this.here) await this.settings(status.cycleMs, status.speed);
    if (run) await this.control("run");
  }

  /** Offers a changed program to the CPU, which goes on with it only if it is in order. */
  async change(id: string): Promise<S7Change | null> {
    const res = await api.s7Change(id, Math.max(0, this.cpu));
    if (res.ok && res.data) return res.data;
    this.refuse(res.error);
    this.beat();
    return null;
  }

  /** The CPU has taken the program. Called together with the change of the project, or the two do not fit. */
  async changed({ status }: S7Change) {
    this.take(status);
    this.said.clear();
    this.notes = (await api.s7Notes()).data ?? [];
    // Nothing moves: it only says anew what of the plant the program does not have.
    await this.build();
    const { item, way } = this;
    this.item = 0;
    if (item) {
      await this.look(item);
      this.way = way;
    }
    this.beat();
  }

  /** After a reload of the window the CPU still runs. */
  async meet() {
    const res = await api.s7Status();
    if (!res.ok || !res.data || res.data.state === "empty") return;
    this.take(res.data);
    this.notes = (await api.s7Notes()).data ?? [];
    this.openList();
    this.beat();
  }

  async unload() {
    await api.s7Unload();
    this.status = null;
    this.notes = [];
    this.live = NO_LIVE;
    this.picture = null;
    this.values.clear();
    this.said.clear();
  }

  async control(action: S7Action) {
    const res = await api.s7Control(action);
    if (!res.ok) return this.refuse(res.error);
    this.take(res.data);
    if (action === "cold" || action === "warm" || action === "restore") this.curves = {};
    if (action !== "run" && action !== "pause" && action !== "step") this.launched = null;
    this.beat();
  }

  async settings(cycleMs: number, speed: number) {
    const res = await api.s7Settings(cycleMs, speed);
    if (res.ok) this.take(res.data);
    else this.refuse(res.error);
  }

  /** The force on a variable, also when it was forced by its tag and is asked for by its address. */
  forceOf(name: string): { name: string; value: string } | undefined {
    if (!this.on || !name || !this.status?.forces.length) return undefined;
    const place = (one: string) => (mirror.tagOf(one)?.address ?? one).toLowerCase();
    const found = this.status.forces.find(([one]) => place(one) === place(name));
    return found && { name: found[0], value: found[1] };
  }

  async write(name: string, value: string): Promise<boolean> {
    const held = this.forceOf(name)?.name ?? (this.values.get(name)?.forced ? name : "");
    // A forced variable would go back at once.
    const res = held ? await api.s7Force(held, value) : await api.s7Write(name, value);
    if (!res.ok) this.refuse(res.error);
    this.beat();
    return res.ok;
  }

  async force(name: string, value: string | null): Promise<boolean> {
    const res = await api.s7Force(name, value);
    if (res.ok) this.take(res.data);
    else this.refuse(res.error);
    this.beat();
    return res.ok;
  }

  async releaseAll() {
    const res = await api.s7ReleaseAll();
    if (res.ok) this.take(res.data);
    this.beat();
  }

  // -- the plant ----------------------------------------------------------------

  /** Hands the plant of this project to the CPU. */
  async build() {
    const res = await api.s7Plant(this.plan);
    this.problems = res.data ?? [];
    this.picture = null;
    if (res.ok) return;
    this.refuse(res.error);
    // Better no machines than the ones of another description.
    if (this.plan) await api.s7Plant(null);
  }

  async setPlan(plan: PlantPlan | null, kind = "") {
    await scene.set({ plant: plan ? JSON.stringify(plan) : "", hmi: scene.texts.hmi }, kind);
  }

  /** Asks for the picture of the plant until the returned function is called. */
  watchPlant(): () => void {
    this.drawn += 1;
    this.beat();
    return () => (this.drawn -= 1);
  }

  /** Time of the CPU when the start of the plant was asked for. */
  launched = $state<number | null>(null);

  /** Presses the buttons that start the plant; the CPU runs for it. */
  async launch() {
    if (this.status?.state !== "run") await this.control("run");
    const res = await api.s7PlantLaunch();
    if (!res.ok) this.refuse(res.error);
    else this.launched = this.status?.nowMs ?? 0;
    if (res.ok) plc.message = t("Rozruch: symulator naciska kolejno przyciski z opisu instalacji.");
    this.beat();
  }

  /** Gives the signals of the plant the values that they begin with. */
  async startValues() {
    for (const { to, value } of this.plan?.initial ?? []) {
      const res = await api.s7Write(to, value);
      if (!res.ok) this.refuse(res.error);
    }
    this.beat();
  }

  async carry(carrier: number, track: number, at: number) {
    const res = await api.s7PlantCarry(carrier, track, at);
    if (!res.ok) this.refuse(res.error);
    this.beat();
  }

  async trip(drive: number, on: boolean) {
    const res = await api.s7PlantTrip(drive, on);
    if (!res.ok) this.refuse(res.error);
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

  /** Asks what these conditions say until the returned function is called. */
  wantSaid(texts: string[], why = false): () => void {
    const key = {};
    this.conditions.set(key, { texts: [...new Set(texts.filter((t) => t.trim()))], why });
    this.beat();
    return () => this.conditions.delete(key);
  }

  private over = new Map<unknown, number>();

  private async askConditions(why: boolean) {
    const all = [...this.conditions.values()].filter((c) => c.why === why).flatMap((c) => c.texts);
    // Who asks why gets the answer as well.
    const other = new Set(why ? [] : [...this.conditions.values()].filter((c) => c.why).flatMap((c) => c.texts));
    const texts = [...new Set(all)].filter((t) => !other.has(t));
    this.over.set(why, Math.max(0, texts.length - ASKED));
    texts.length = Math.min(texts.length, ASKED);
    if (!texts.length) return;
    const res = await api.s7Ask(texts, why);
    if (!res.ok || !res.data) return;
    res.data.forEach((now, i) => {
      const text = texts[i]!;
      const old = this.said.get(text);
      if (!old || old.value !== now.value || old.holds !== now.holds || old.error !== now.error || why && JSON.stringify(old.missing) !== JSON.stringify(now.missing)) this.said.set(text, now);
    });
  }

  /** Presses a button; it stays so until `letGo`. */
  async press(name: string, value: string) {
    if (!this.on || this.pressed.has(name)) return;
    const back = value === "FALSE" ? "TRUE" : "FALSE";
    this.pressed.set(name, { since: performance.now(), back });
    if (!(await this.write(name, value))) this.pressed.delete(name);
  }

  /** Lets go of a button, or of all of them. */
  letGo(name?: string) {
    const least = Math.max(HOLD, 2 * (this.status?.cycleMs ?? 0));
    for (const [one, { since, back }] of [...this.pressed]) {
      if (name !== undefined && one !== name) continue;
      setTimeout(() => {
        this.pressed.delete(one);
        void this.write(one, back);
      }, Math.max(0, least - (performance.now() - since)));
    }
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

  /** Reads again at once. */
  soon() {
    this.beat();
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
      const names = [...new Set([...[...this.wanted.values()].flat(), ...this.list])];
      this.over.set("names", Math.max(0, names.length - MOST));
      names.length = Math.min(names.length, MOST);
      const { list } = this;
      const [status, values, live, picture, curves] = await Promise.all([
        api.s7Status(),
        this.on && names.length ? api.s7Read(names) : null,
        this.on && item ? api.s7Live(item, way) : null,
        this.on && this.drawn > 0 ? api.s7PlantPicture() : null,
        // The scans draw them, so that a pulse between two readings is not lost.
        this.on && list.length ? api.s7Curves(list) : null,
        this.on ? this.askConditions(false) : null,
        this.on ? this.askConditions(true) : null,
      ]);
      this.cut = [...this.over.values()].reduce((a, b) => a + b, 0);
      if (status.ok) this.take(status.data);
      if (picture?.ok) this.picture = picture.data ?? null;
      if (values?.ok && values.data) {
        values.data.forEach((v, i) => {
          const name = names[i]!;
          const old = this.values.get(name);
          // Only what has changed is drawn again.
          if (old === undefined || old?.value !== v?.value || old?.forced !== v?.forced) this.values.set(name, v);
        });
      }
      if (curves?.ok && curves.data && this.list === list) {
        const { data } = curves;
        this.curves = Object.fromEntries(list.flatMap((name, i) => (data[i] ? [[name, data[i]]] : [])));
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

  /** Lists of older versions were kept in the window under the name of the project; they move into the project. */
  openList() {
    if (plc.activeProjectId === null || readMeta(WATCH)) return;
    const old = `s7-watch:${plc.projectName}`;
    try {
      const [list, sliders] = [localStorage.getItem(old), localStorage.getItem(`${old}:sliders`)];
      if (!list) return;
      const kept = readWatch(`{"list":${list},"sliders":${sliders ?? "{}"}}`);
      if (kept.list.length) this.keepWatch(kept.list, kept.sliders);
      localStorage.removeItem(old);
      localStorage.removeItem(`${old}:sliders`);
    } catch {
      // Without the storage of the window there is nothing to move.
    }
  }

  private keepWatch(list: string[], sliders: Sliders) {
    keepMeta(WATCH, list.length ? JSON.stringify({ list, sliders }) : "");
  }

  setSlider(name: string, range: [number, number] | null) {
    const { [name]: _, ...rest } = this.sliders;
    this.keepWatch(this.list, range ? { ...rest, [name]: range } : rest);
  }

  async add(name: string): Promise<boolean> {
    const wanted = name.trim();
    this.openList();
    if (!wanted || this.list.includes(wanted)) return !!wanted;
    // Without a loaded program nobody can say whether there is such a variable.
    if (!this.on) {
      this.keepWatch([...this.list, wanted], this.sliders);
      return true;
    }
    const res = await api.s7Read([wanted]);
    if (!res.ok || !res.data?.[0]) {
      this.refuse(res.ok ? `S7_NO_VARIABLE: ${wanted}` : res.error);
      return false;
    }
    this.values.set(wanted, res.data[0]);
    this.keepWatch([...this.list, wanted], this.sliders);
    return true;
  }

  remove(name: string) {
    const { [name]: _slider, ...sliders } = this.sliders;
    this.keepWatch(this.list.filter((n) => n !== name), sliders);
    const { [name]: _, ...rest } = this.curves;
    this.curves = rest;
  }
}

export const s7 = new S7Store();
scene.onPlant = async () => {
  if (s7.on) await s7.build();
};
