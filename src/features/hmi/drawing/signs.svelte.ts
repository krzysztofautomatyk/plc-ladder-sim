/** The signals of the open project on its drawing: which there are, where they stand, what is chosen. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";
import { SvelteSet } from "svelte/reactivity";
import { api } from "../../../shared/ipc/api";
import { plc } from "../../../shared/stores/plc.svelte";
import { mirror } from "../../mirror/mirror.svelte";
import { s7 } from "../../sim7/s7.svelte";
import { scene } from "../../sim7/scene.svelte";
import type { S7Effects, S7Signal } from "../../../shared/types/s7";
import { errorText } from "../../sim7/words";
import { editor } from "../editor/editor.svelte";
import { boxOf, withItems } from "../hmi";
import {
  confirmation,
  dropped,
  givenOf,
  keyOf,
  layerOf,
  linked,
  ofDriveSignal,
  spotsOf,
  sureOf,
  unusual,
  zonesOf,
  type Layer,
} from "../signals";
import type { Mark } from "../types";

export const VISUAL = perLanguage(() => ({ key: "visual", label: t("Wizualizacja") }));

class Signs {
  all = $state.raw<S7Signal[]>([]);
  error = $state("");
  loading = $state(false);
  private of = "";

  readonly byName = $derived(new Map(this.all.flatMap((s) => [s.name, s.second].filter(Boolean).map((n): [string, S7Signal] => [keyOf(n), s]))));
  /** Spare channels need no place. */
  readonly used = $derived(this.all.filter((s) => !s.spare));
  readonly spots = $derived(spotsOf(editor.hmi));
  readonly missing = $derived(this.used.filter((s) => !this.spots.has(keyOf(s.name))));
  readonly safety = $derived(this.used.filter((s) => sureOf(s, this.spots.get(keyOf(s.name))?.mark)));
  readonly safetyPlaced = $derived(this.safety.filter((s) => this.spots.has(keyOf(s.name))).length);
  readonly given = $derived(givenOf(s7.plan));
  readonly proposed = $derived(editor.screens.reduce((n, s) => n + (s.items ?? []).filter((i) => i.proposed).length, 0));

  /** Layers that are switched off. */
  readonly hidden = new SvelteSet<Layer>();
  onlyUnusual = $state(false);
  /** The signal, or the drive, that the panel is about. */
  chosen = $state("");
  drive = $state("");
  /** Something to bring into sight on the open screen. */
  goal = $state.raw<{ item: string } | null>(null);
  /** The panel beside the drawing. */
  panel = $state(false);
  mapping = $state(false);
  /** The set of values that the panel is about instead. */
  set = $state("");

  /** Follows the open import. */
  async follow(id: string) {
    if (id === this.of) return;
    this.of = id;
    this.all = [];
    this.error = "";
    this.chosen = "";
    this.drive = "";
    this.picked = null;
    if (!id) return;
    this.loading = true;
    const res = await api.s7Signals(id);
    if (this.of !== id) return;
    this.loading = false;
    if (res.ok) this.all = res.data ?? [];
    else this.error = errorText(res.error);
  }

  signal(name: string): S7Signal | undefined {
    return this.byName.get(keyOf(name));
  }

  /** What is unusual about a signal now. */
  unusual(mark: Mark): string[] {
    if (!s7.on) return [];
    return unusual(this.signal(mark.to), s7.value(mark.to), s7.value(mark.second ?? ""), this.given.get(keyOf(mark.to))?.value);
  }

  /** What is forced is always there, whatever is switched off. */
  visible(mark: Mark): boolean {
    if (s7.value(mark.to)?.forced || s7.value(mark.second ?? "")?.forced) return true;
    const signal = this.signal(mark.to);
    if (this.hidden.has(layerOf(signal, sureOf(signal, mark)))) return false;
    return !this.onlyUnusual || this.unusual(mark).length > 0;
  }

  choose(name: string) {
    this.set = "";
    this.chosen = this.signal(name)?.name ?? name;
    this.drive = "";
    this.panel = true;
    this.picked = null;
  }

  openSet(id: string) {
    this.set = id;
  }

  chooseDrive(name: string) {
    this.set = "";
    this.drive = name;
    this.chosen = "";
    this.panel = true;
    this.picked = null;
  }

  /** Shows a signal on the drawing; without a place its page says so. */
  show(name: string) {
    mirror.open(VISUAL());
    editor.editing = false;
    this.choose(name);
    const spot = this.spots.get(keyOf(name));
    if (!spot) return;
    if (editor.screen?.id !== spot.screen) editor.open(spot.screen);
    this.goal = { item: spot.item };
  }

  // -- places ----------------------------------------------------------------------

  /** Puts all signals without a place where the screens of the panels show their devices. */
  async map() {
    const { hmi } = scene.texts;
    const project = plc.activeProjectId;
    if (this.mapping || editor.error) return;
    this.mapping = true;
    const res = await api.s7SignalMap(mirror.id, hmi);
    this.mapping = false;
    if (!res.ok || !res.data) return void (plc.message = t("Nie rozmieszczono: {0}", errorText(res.error)));
    if (plc.activeProjectId !== project || scene.texts.hmi !== hmi) return void (plc.message = t("Nie rozmieszczono: wizualizacja zmieniła się w międzyczasie. Kliknij jeszcze raz."));
    const { shown, listed, left } = res.data;
    await scene.set({ plant: scene.texts.plant, hmi: res.data.hmi });
    editor.open("sygnaly");
    plc.message = t("Na linii: {0}, obok przy szafach: {1}{2}. To propozycja do zatwierdzenia.", shown, listed, left ? t(", bez miejsca: {0}", left) : "");
  }

  /** Puts signals under the pointer; false: that was not on the drawing. */
  drop(signals: S7Signal[], label: string, x: number, y: number): boolean {
    const at = editor.placeAt(x, y);
    if (!at) return false;
    const { symbols } = editor;
    const over = [...editor.items].reverse().find((i) => {
      if (i.kind !== "signals") return false;
      const b = boxOf(i, symbols);
      return at[0] >= b.x && at[1] >= b.y && at[0] <= b.x + b.w && at[1] <= b.y + b.h;
    });
    editor.change((items) => dropped(items, signals, label, at, over?.id ?? null));
    return true;
  }

  // -- what the user confirms --------------------------------------------------------

  /** Notes on the drawing that a person has checked: this signal is about safety. */
  async confirm(signal: S7Signal, yes: boolean) {
    const spot = this.spots.get(keyOf(signal.name));
    if (!spot || !editor.screens.some((s) => s.id === spot.screen)) return;
    const confirmed = yes ? confirmation(signal, new Date()) : undefined;
    const change = (m: Mark): Mark => (keyOf(m.to) === keyOf(spot.mark.to) ? { ...m, confirmed } : m);
    editor.save(withItems(editor.hmi, spot.screen, (items) => items.map((i) => (i.id === spot.item ? { ...i, signals: i.signals?.map(change) } : i))));
    const res = await api.s7SignalConfirmed([signal.name, signal.second].filter(Boolean), yes);
    if (!res.ok) plc.message = t("Zapisano, ale bez wpisu w dzienniku: {0}", res.error);
  }

  // -- what a contact stops ------------------------------------------------------------

  private found = $state.raw<{ of: string; at: string; effects: S7Effects } | null>(null);
  private readonly key = $derived(`${mirror.id}|${scene.texts.plant}`);
  /** Only as long as the program and the description are the ones of the trial. */
  readonly effects = $derived(this.found?.of === this.key ? this.found.effects : null);
  readonly effectsAt = $derived(this.effects ? (this.found?.at ?? "") : "");
  counting = $state(false);
  readonly zones = $derived(zonesOf(this.effects));
  readonly contacts = $derived((this.effects?.sources ?? []).map((source) => ({ source, link: linked(source.name, this.all) })));
  /** A zone or a contact that was clicked: its drives stand out on the drawing. */
  picked = $state.raw<{ title: string; drives: string[]; contacts: string[] } | null>(null);

  async countEffects() {
    if (this.counting || !s7.on) return;
    this.counting = true;
    const of = this.key;
    const res = await api.s7Effects();
    this.counting = false;
    if (res.ok && res.data) this.found = { of, at: s7.status?.clock ?? "", effects: res.data };
    else plc.message = t("Nie policzono skutków: {0}", errorText(res.error));
  }

  /** The contacts of the circuit that this signal is. */
  readonly ofChosen = $derived(this.chosen ? this.contacts.filter((c) => c.link && keyOf(c.link.signal.name) === keyOf(this.chosen)) : []);
  /** The drive whose torque the chosen signal is. */
  readonly driveOfChosen = $derived.by(() => {
    const signal = this.chosen ? this.signal(this.chosen) : undefined;
    return (s7.plan?.drives ?? []).find((d) => ofDriveSignal(signal, d.name))?.name ?? "";
  });
  readonly stopping = $derived(this.drive ? this.contacts.filter((c) => c.source.drives.includes(this.drive)) : []);

  /** Drives and contacts that stand out now; null: nothing does. */
  readonly lit = $derived.by<{ drives: Set<string>; contacts: Set<string> } | null>(() => {
    const names = (of: typeof this.contacts) => new Set(of.flatMap((c) => (c.link ? [keyOf(c.link.signal.name)] : [])));
    if (this.picked) {
      const own = new Set(this.picked.contacts);
      return { drives: new Set(this.picked.drives), contacts: names(this.contacts.filter((c) => own.has(c.source.name))) };
    }
    if (this.drive && this.effects) return { drives: new Set([this.drive]), contacts: names(this.stopping) };
    const drives = new Set(this.ofChosen.flatMap((c) => c.source.drives));
    return drives.size ? { drives, contacts: names(this.ofChosen) } : null;
  });

  isLit(mark: Mark): boolean {
    const { lit } = this;
    if (!lit) return false;
    if (lit.contacts.has(keyOf(mark.to))) return true;
    const signal = this.signal(mark.to);
    return [...lit.drives].some((d) => ofDriveSignal(signal, d));
  }
}

export const signs = new Signs();
