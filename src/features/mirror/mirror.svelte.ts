/** The imported project of TIA Portal that belongs to the open project, and what is open of it. */
import { SvelteMap } from "svelte/reactivity";
import { api } from "../../shared/lib/api";
import { plc } from "../../shared/stores/plc.svelte";
import { deviceFacts, type DeviceFacts } from "./hardware";
import type { MirrorIndex, MirrorItem } from "./types";

/** Metadata of the main program: the name of the file with the imported project. */
export const MIRROR = "tia:mirror";

export interface MirrorTab {
  key: string;
  label: string;
}

export const kindOf = (item: MirrorItem): string =>
  item.kind === "type" ? "UDT" : item.class?.endsWith("DB") ? "DB" : (item.class ?? "");

export const labelOf = (item: MirrorItem): string =>
  item.kind === "block" || item.kind === "system" ? `${item.name} [${kindOf(item)}${item.number}]` : item.name;

/** Why TIA Portal does not hand out a block, and what to do about it. */
export function reasonOf(item: MirrorItem): string {
  const error = item.error ?? "";
  const safety = item.language?.startsWith("F_");
  if (/inconsistent/i.test(error)) {
    return safety
      ? "Blok Safety nie jest skompilowany, a program Safety chroni hasło. Skompiluj go w TIA Portal po podaniu hasła i zaimportuj projekt ponownie."
      : "Blok nie jest skompilowany. Skompiluj go w TIA Portal i zaimportuj projekt ponownie.";
  }
  if (/not permitted/i.test(error)) return "Blok jest chroniony albo utworzony przez system Safety, więc TIA Portal go nie udostępnia.";
  return error.split("\n").at(-1)!.trim();
}

class MirrorStore {
  index = $state.raw<MirrorIndex | null>(null);
  error = $state("");
  loading = $state(false);
  tabs = $state<MirrorTab[]>([]);
  active = $state("");
  /** Network of the active block to go to. */
  private bodies = new SvelteMap<number, MirrorItem>();
  private asked = new Set<number>();
  private loaded = "";

  readonly id = $derived(plc.mainProgram.program.metadata?.[MIRROR] ?? "");
  readonly devices = $derived.by<DeviceFacts[]>(() => (this.index?.devices ?? []).map(deviceFacts));
  readonly items = $derived.by(() => {
    const all = new Map<number, MirrorItem>();
    for (const cpu of this.index?.cpus ?? []) for (const item of cpu.items) all.set(item.id, item);
    return all;
  });
  /** Blocks by name, for the jump from a call. */
  readonly byName = $derived.by(() => {
    const all = new Map<string, MirrorItem>();
    for (const item of this.items.values()) {
      if (item.kind === "block" || item.kind === "type" || item.kind === "system") all.set(item.name.toLowerCase(), item);
    }
    return all;
  });

  /** Follows the open project. */
  async follow(id: string) {
    if (id === this.loaded) return;
    this.loaded = id;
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
    if (res.ok && res.data) this.index = res.data;
    else this.error = "Na tym komputerze nie ma danych importu z TIA Portal. Zaimportuj projekt jeszcze raz.";
  }

  /** Puts a fresh import into the open project. */
  take(id: string, index: MirrorIndex) {
    this.loaded = id;
    this.index = index;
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
    const start = [...this.items.values()].find((i) => i.class === "OB" && i.number === 1);
    if (start) this.openItem(start);
    else this.open({ key: "net", label: "Devices & networks" });
  }

  open(tab: MirrorTab) {
    if (!this.tabs.some((t) => t.key === tab.key)) this.tabs = [...this.tabs, tab];
    this.active = tab.key;
    plc.setView("mirror");
  }

  openItem(item: MirrorItem) {
    this.open({ key: `item:${item.id}`, label: labelOf(item) });
  }

  openDevice(name: string) {
    this.open({ key: `dev:${name}`, label: name });
  }

  /** Opens the block or type with this name, if it was imported. */
  goTo(name: string): boolean {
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
      if (plc.view === "mirror") plc.setView("ladder");
    }
  }

  /** The whole block; it is loaded when it is looked at for the first time. */
  item(id: number): MirrorItem | undefined {
    return this.bodies.get(id);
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
      this.error = res.error ?? "Nie udało się odczytać bloku.";
    }
  }
}

export const mirror = new MirrorStore();
