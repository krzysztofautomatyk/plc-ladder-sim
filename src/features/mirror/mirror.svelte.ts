/** The imported project of TIA Portal that belongs to the open project, and what is open of it. */
import { t } from "../../shared/i18n/index.svelte";
import { SvelteMap } from "svelte/reactivity";
import { api } from "../../shared/ipc/api";
import { importOf, MIRROR } from "../../shared/project/imported";
import { plc } from "../../shared/stores/plc.svelte";
import { deviceFacts, titleOf, type DeviceFacts } from "./hardware/hardware";
import { cpuTags, ioList, ioModules, moduleOf, parseAddress, withAddress } from "./hardware/io";
import { pictures } from "./hardware/pictures.svelte";
import { intoCall, outOfCall } from "./blocks/operands";
import { inLanguage } from "./texts";
import type {
  MirrorCall,
  MirrorChanges,
  MirrorHardware,
  MirrorHit,
  MirrorIndex,
  MirrorItem,
  MirrorPart,
  MirrorPlace,
  MirrorTag,
  MirrorUse,
} from "../../shared/types/mirror";

const LANGUAGE = "plc-sim-import-language";
const remembered = () => (typeof localStorage === "undefined" ? "" : (localStorage.getItem(LANGUAGE) ?? ""));

/** Metadata of the main program: the name of the file with the imported project. */
export { MIRROR };

/** One step of the way from an OB down to the open block. */
export interface Step {
  item: number;
  /** The network and box of the call that led further down. */
  network: number;
  part: number;
}

export interface MirrorTab {
  key: string;
  label: string;
}

export const kindOf = (item: MirrorItem): string =>
  item.kind === "type" ? "UDT" : item.class?.endsWith("DB") ? "DB" : (item.class ?? "");

/** Where in a block it is: a GRAPH sequence has no numbered networks. */
export const placeName = (network: number) => (network ? t("sieć {0}", network) : t("sekwencja"));

export const labelOf = (item: MirrorItem): string =>
  item.kind === "block" || item.kind === "system" ? `${item.name} [${kindOf(item)}${item.number}]` : item.name;

/** Why TIA Portal does not hand out a block, and what to do about it. */
export function reasonOf(item: MirrorItem): string {
  const error = item.error ?? "";
  const safety = item.language?.startsWith("F_");
  if (/inconsistent/i.test(error)) {
    return safety
      ? t("Blok Safety nie jest skompilowany, a program Safety chroni hasło. Skompiluj go w TIA Portal po podaniu hasła i zaimportuj projekt ponownie.")
      : t("Blok nie jest skompilowany. Skompiluj go w TIA Portal i zaimportuj projekt ponownie.");
  }
  if (/not permitted/i.test(error)) return t("Blok jest chroniony albo utworzony przez system Safety, więc TIA Portal go nie udostępnia.");
  return error.split("\n").at(-1)!.trim();
}

interface Place {
  tab: MirrorTab;
  way: Step[];
  selected: string;
}

function groupBy(calls: MirrorCall[], key: (c: MirrorCall) => number): Map<number, MirrorCall[]> {
  const all = new Map<number, MirrorCall[]>();
  for (const c of calls) all.set(key(c), [...(all.get(key(c)) ?? []), c]);
  return all;
}

class MirrorStore {
  index = $state.raw<MirrorIndex | null>(null);
  error = $state("");
  loading = $state(false);
  tabs = $state<MirrorTab[]>([]);
  active = $state("");
  /** Just imported: the result is told until the user closes it. */
  fresh = $state(false);
  /** The variable that was clicked, as it is called in the open block. */
  selected = $state("");
  uses = $state.raw<MirrorUse[] | null>(null);
  /** Tags and screens of the panels that show the marked variable. */
  onPanels = $state.raw<MirrorHit[]>([]);
  private wantedLanguage = $state(remembered());
  /** Addresses beside the tags in the networks. */
  addresses = $state(true);
  /** The search in the whole project is open. */
  searching = $state(false);
  /** What the last refresh has brought. */
  changes = $state.raw<MirrorChanges | null>(null);
  /** The module that was chosen in a station. */
  module = $state.raw<MirrorHardware | null>(null);
  /** The input or output of it that one came for, for example `%I1.5`. */
  channel = $state("");
  private tables = $state.raw<MirrorItem[]>([]);
  /** The calls above the open block, from the top. */
  way = $state.raw<Step[]>([]);
  /** A network to bring into sight. */
  goal = $state.raw<{ item: number; network: number } | null>(null);
  calls = $state.raw<MirrorCall[]>([]);
  readonly callers = $derived(groupBy(this.calls, (c) => c.to));
  readonly callees = $derived(groupBy(this.calls, (c) => c.from));
  /** What was open before, for the way back; and what one came back from. */
  past = $state.raw<Place[]>([]);
  future = $state.raw<Place[]>([]);
  private moving = false;
  private asking = 0;
  private bodies = new SvelteMap<number, MirrorItem>();
  private asked = new Set<number>();
  private loaded = "";

  readonly id = $derived(importOf(plc.mainProgram));
  readonly devices = $derived.by<DeviceFacts[]>(() => (this.index?.devices ?? []).map(deviceFacts));
  readonly items = $derived.by(() => {
    const all = new Map<number, MirrorItem>();
    for (const part of [...(this.index?.cpus ?? []), ...(this.index?.panels ?? [])]) for (const item of part.items) all.set(item.id, item);
    return all;
  });
  readonly languages = $derived(this.index?.languages ?? []);
  readonly language = $derived(this.languages.includes(this.wantedLanguage) ? this.wantedLanguage : (this.languages[0] ?? ""));
  /** Tags in the clock byte and system byte of a CPU. */
  cpuTags = (item: MirrorHardware) => cpuTags(item, this.tables);
  readonly allTags = $derived(this.tables.flatMap((t) => t.body?.tags ?? []));
  /** The tags of the other tables of the same CPU. */
  tagsBeside = (table: number): MirrorTag[] => this.tables.filter((x) => x.id !== table && this.cpuOf(x.id) === this.cpuOf(table)).flatMap((x) => x.body?.tags ?? []);
  readonly tagNames = $derived(this.tables.flatMap((t) => (t.body?.tags ?? []).map((tag) => tag.name)));
  readonly io = $derived.by(() => ioList(this.tables, this.devices));
  private readonly ioModules = $derived.by(() => ioModules(this.devices));
  /** Every CPU has names of its own; those of the chosen one count. */
  private wantedCpu = $state("");
  readonly cpu = $derived(Math.max(0, (this.index?.cpus ?? []).findIndex((c) => c.name === this.wantedCpu)));
  readonly cpuName = $derived(this.index?.cpus[this.cpu]?.name ?? "");
  readonly cpuNames = $derived((this.index?.cpus ?? []).map((c) => c.name));
  private readonly cpuOfItem = $derived(new Map((this.index?.cpus ?? []).flatMap((c, at) => c.items.map((i): [number, number] => [i.id, at]))));
  chooseCpu = (at: number) => (this.wantedCpu = this.cpuNames[at] ?? "");
  /** The CPU that an item belongs to; what is in none counts for the chosen one. */
  cpuOf = (id: number): number => this.cpuOfItem.get(id) ?? this.cpu;
  private readonly tags = $derived(
    new Map(this.tables.filter((t) => this.cpuOf(t.id) === this.cpu).flatMap((t) => (t.body?.tags ?? []).map((tag): [string, MirrorTag] => [tag.name.toLowerCase(), tag]))),
  );
  /** Blocks by name, for the jump from a call. */
  readonly byName = $derived.by(() => {
    const all = new Map<string, MirrorItem>();
    for (const item of this.index?.cpus[this.cpu]?.items ?? []) {
      if (item.kind === "block" || item.kind === "type" || item.kind === "system") all.set(item.name.toLowerCase(), item);
    }
    return all;
  });

  /** Follows the open project. */
  async follow(id: string) {
    if (id === this.loaded) return;
    this.loaded = id;
    this.loading = false;
    this.fresh = false;
    this.index = null;
    this.error = "";
    this.tabs = [];
    this.active = "";
    this.bodies.clear();
    this.asked.clear();
    if (!id) return;
    this.loading = true;
    const res = await api.tiaMirrorIndex(id);
    if (this.loaded !== id) return;
    this.loading = false;
    if (res.ok && res.data) {
      this.index = res.data;
      this.draw(id);
    } else this.error = t("Na tym komputerze nie ma danych importu z TIA Portal. Zaimportuj projekt jeszcze raz.");
  }

  // -- texts and addresses --------------------------------------------------------

  /** A text of the project in the chosen language. */
  tr(text: string | undefined): string {
    return inLanguage(text, this.language);
  }

  speak(language: string) {
    this.wantedLanguage = language;
    try {
      localStorage.setItem(LANGUAGE, language);
    } catch {
      // It is asked for again next time.
    }
  }

  /** The PLC tag that an operand is, or null for a member of a DB and a local one. */
  tagOf(operand: string): MirrorTag | null {
    const name = operand.match(/^"([^"]+)"(?::P)?$/)?.[1];
    return (name && this.tags.get(name.toLowerCase())) || null;
  }

  /** An operand as it is drawn: with its address in front, when that is wanted. */
  shown(text: string): string {
    return this.addresses && this.tags.size ? withAddress(text, (name) => this.tags.get(name.toLowerCase())?.address) : text;
  }

  moduleAt(address: string) {
    return moduleOf(parseAddress(address), this.ioModules);
  }

  openModule(address: string) {
    const found = this.moduleAt(address);
    if (!found) return;
    this.openDevice(found.device);
    this.module = found.item;
    this.channel = address;
  }

  openTag(name: string, table: number) {
    const item = this.items.get(table);
    if (!item) return;
    this.openItem(item);
    this.select(`"${name}"`, true);
  }

  openPlace(place: MirrorPlace, operand = "") {
    const item = this.items.get(place.item);
    if (!item) return;
    this.openItem(item);
    if (operand) this.select(operand, true);
    if (place.network) this.goal = { item: place.item, network: place.network };
  }

  /** Puts a fresh import into the open project; a refreshed one keeps what is open. */
  take(id: string, index: MirrorIndex, changes: MirrorChanges | null = null) {
    const keep = changes ? { tabs: this.tabs, items: this.items, active: this.active } : null;
    this.changes = changes;
    this.loaded = id;
    this.loading = false;
    this.index = index;
    this.fresh = true;
    this.draw(id);
    this.error = "";
    this.tabs = [];
    this.bodies.clear();
    this.asked.clear();
    const main = plc.mainProgram.id;
    plc.programs = plc.programs.map((p) =>
      p.id === main ? { ...p, program: { ...p.program, metadata: { ...p.program.metadata, [MIRROR]: id } } } : p,
    );
    // Undo would take the import away again.
    plc.historyEpoch += 1;
    void plc.persistWorkspace();
    if (keep) {
      // Numbers of the items are new, their names are not.
      const byLabel = new Map([...this.items.values()].map((i) => [`${i.kind}|${i.name}`, i]));
      const place = (key: string) => {
        const old = key.startsWith("item:") ? keep.items.get(Number(key.slice(5))) : undefined;
        const now = old && byLabel.get(`${old.kind}|${old.name}`);
        return !key.startsWith("item:") ? key : now ? `item:${now.id}` : "";
      };
      this.tabs = keep.tabs.map((t) => ({ ...t, key: place(t.key) })).filter((t) => t.key);
      this.active = place(keep.active) || this.tabs[0]?.key || "";
      if (this.active) return plc.setView("mirror");
    }
    // The result of the import, and no program: that one is opened from the tree.
    this.open({ key: "net", label: t("Devices & networks") });
  }

  /** The same import with something added; its blocks and what is open stay. */
  replace(id: string, index: MirrorIndex) {
    this.loaded = id;
    this.index = index;
    const main = plc.mainProgram.id;
    plc.programs = plc.programs.map((p) =>
      p.id === main ? { ...p, program: { ...p.program, metadata: { ...p.program.metadata, [MIRROR]: id } } } : p,
    );
    void plc.persistWorkspace();
  }

  private draw(id: string) {
    void pictures.load(id, this.devices.map((d) => d.picture));
    this.calls = [];
    this.tables = [];
    this.module = null;
    void api.tiaMirrorTags(id).then((res) => {
      if (this.loaded === id && res.ok) this.tables = res.data ?? [];
    });
    this.past = [];
    this.future = [];
    this.way = [];
    this.select("");
    void api.tiaMirrorCalls(id).then((res) => {
      if (this.loaded === id && res.ok) this.calls = res.data ?? [];
    });
  }

  private get place(): Place | null {
    const tab = this.tabs.find((t) => t.key === this.active);
    return tab ? { tab, way: this.way, selected: this.selected } : null;
  }

  /** One step back or forward, as in a browser. */
  travel(back: boolean) {
    const from = back ? this.past : this.future;
    const to = from.at(-1);
    const here = this.place;
    if (!to) return;
    this.moving = true;
    this.open(to.tab);
    this.moving = false;
    this.way = to.way;
    this.select(to.selected, true, true);
    const other = here ? [here] : [];
    if (back) [this.past, this.future] = [from.slice(0, -1), [...this.future, ...other]];
    else [this.past, this.future] = [[...this.past, ...other], from.slice(0, -1)];
  }

  open(tab: MirrorTab) {
    const here = this.place;
    if (!this.moving && here && here.tab.key !== tab.key) {
      this.past = [...this.past.slice(-49), here];
      this.future = [];
    }
    if (!this.tabs.some((t) => t.key === tab.key)) this.tabs = [...this.tabs, tab];
    this.active = tab.key;
    plc.setView("mirror");
  }

  /** The id of the open block, or null. */
  get current(): number | null {
    return this.active.startsWith("item:") ? Number(this.active.slice(5)) : null;
  }

  // -- a variable ---------------------------------------------------------------

  /** Marks a variable everywhere and looks for its places. The same one again: none. */
  select(operand: string, again = false, jump = false) {
    this.selected = !again && operand === this.selected ? "" : operand;
    this.uses = null;
    this.onPanels = [];
    const asked = ++this.asking;
    if (!this.selected) return;
    if ((this.index?.panels?.length || this.index?.tables?.some((t) => t.key === "references")) && !this.selected.startsWith("#")) {
      void api.tiaMirrorPanels(this.loaded, this.selected).then((res) => {
        if (asked === this.asking && res.ok) this.onPanels = res.data ?? [];
      });
    }
    void api.tiaMirrorUses(this.loaded, this.selected, this.current).then((res) => {
      if (asked !== this.asking) return;
      this.uses = res.ok ? (res.data ?? []) : [];
      const first = jump && this.uses.find((u) => u.item === this.current);
      if (first) this.goal = { item: first.item, network: first.network };
    });
  }

  // -- the hierarchy ----------------------------------------------------------------

  private partOf(item: number, network: number, part: number): MirrorPart | undefined {
    return this.bodies.get(item)?.body?.networks[network - 1]?.graph?.parts.find((p) => p.id === part);
  }

  /** Into the block of a call. The marked variable becomes the parameter that it is wired to. */
  async enter(call: { from: number; network: number; part: number; to: number }) {
    const target = this.items.get(call.to);
    if (!target) return;
    await this.load(call.from);
    const selected = intoCall(this.partOf(call.from, call.network, call.part), this.selected);
    // Only the way that leads here counts, also after a jump from the tree.
    const above = this.way.at(-1);
    const fits = !above || this.calls.some((c) => c.from === above.item && c.network === above.network && c.to === call.from);
    const way = [...(fits ? this.way : []), { item: call.from, network: call.network, part: call.part }];
    this.openItem(target);
    this.way = way;
    this.select(selected, true, true);
  }

  /** Back up to a step of the way, with the variable that stands behind the parameter. */
  async leave(at = this.way.length - 1) {
    let selected = this.selected;
    for (const step of this.way.slice(at).reverse()) {
      await this.load(step.item);
      selected = outOfCall(this.partOf(step.item, step.network, step.part), selected);
    }
    const step = this.way[at];
    const target = step && this.items.get(step.item);
    if (!step || !target) return;
    const way = this.way.slice(0, at);
    this.openItem(target);
    this.way = way;
    this.goal = { item: step.item, network: step.network };
    this.select(selected, true);
  }

  /** Up to a block that calls this one. */
  async rise(call: MirrorCall) {
    this.way = [{ item: call.from, network: call.network, part: call.part }];
    await this.leave(0);
  }

  /** To one place of the marked variable. */
  visit(use: MirrorUse) {
    const item = this.items.get(use.item);
    if (!item) return;
    const { selected, uses } = this;
    if (use.item !== this.current) this.openItem(item);
    this.goal = { item: use.item, network: use.network };
    // The list stays: one goes through it.
    this.selected = selected;
    this.uses = uses;
  }

  openItem(item: MirrorItem) {
    this.chooseCpu(this.cpuOf(item.id));
    const other = item.id !== this.current;
    this.open({ key: `item:${item.id}`, label: labelOf(item) });
    this.way = [];
    // A local variable means something else in another block.
    if (other && this.selected.startsWith("#")) this.select("");
  }

  openDevice(name: string) {
    this.module = null;
    this.channel = "";
    const facts = this.devices.find((d) => d.name === name);
    this.open({ key: `dev:${name}`, label: facts ? titleOf(facts) : name });
  }

  /** Opens the block or type with this name, if it was imported. */
  goTo(name: string, network = 0, part = 0): boolean {
    const from = this.current;
    const called = this.byName.get(name.replace(/^"|"$/g, "").toLowerCase());
    if (from !== null && network && called && ["FB", "FC"].includes(called.class ?? "")) {
      void this.enter({ from, network, part, to: called.id });
      return true;
    }
    const found = this.byName.get(name.replace(/^"|"$/g, "").toLowerCase());
    if (found) this.openItem(found);
    return !!found;
  }

  close(key: string) {
    const at = this.tabs.findIndex((t) => t.key === key);
    this.tabs = this.tabs.filter((t) => t.key !== key);
    if (this.active !== key) return;
    const next = this.tabs[at] ?? this.tabs[at - 1];
    if (next) this.active = next.key;
    else {
      this.active = "";
      if (plc.view === "mirror") plc.setView("none");
    }
  }

  /** The whole block; it is loaded when it is looked at for the first time. */
  item(id: number): MirrorItem | undefined {
    return this.bodies.get(id);
  }

  /** After a change every block is asked for again. */
  forget() {
    this.bodies.clear();
    this.asked.clear();
    if (this.loaded) this.draw(this.loaded);
  }

  async load(id: number) {
    if (this.asked.has(id) || !this.loaded) return;
    this.asked.add(id);
    const project = this.loaded;
    const res = await api.tiaMirrorItem(project, id);
    if (this.loaded !== project) return;
    if (res.ok && res.data) this.bodies.set(id, res.data);
    else {
      this.asked.delete(id);
      this.error = res.error ?? t("Nie udało się odczytać bloku.");
    }
  }
}

export const mirror = new MirrorStore();
