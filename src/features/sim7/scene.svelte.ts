/**
 * The plant around the simulated CPU and its visualization: two texts of the open project that
 * change together, with a history of their own. An AI client changes them as well.
 */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { plc } from "../../shared/stores/plc.svelte";
import type { S7Offered } from "../../shared/types/s7";

export interface SceneTexts {
  plant: string;
  hmi: string;
}

const STEPS = 100;
/** Tabs whose changes are in this history and not in the one of the program. */
export const OF_SCENE = ["signals", "visual", "plant"];

class SceneStore {
  readonly texts = $derived.by<SceneTexts>(() => {
    const all = plc.mainProgram.program.metadata;
    return { plant: all?.["s7:plant"] ?? "", hmi: all?.["s7:hmi"] ?? "" };
  });
  private past = $state.raw<SceneTexts[]>([]);
  private future = $state.raw<SceneTexts[]>([]);
  /** The project that the history belongs to. */
  private of = $state<string | null>(null);
  /** Changes of the same kind in a row are one step. */
  private kind = "";
  /** What a client has saved for the open project, until the user has decided. */
  offered = $state.raw<S7Offered | null>(null);
  /** The CPU learns of another plant. */
  onPlant: () => Promise<void> = async () => {};

  readonly canUndo = $derived(this.of === plc.activeProjectId && this.past.length > 0);
  readonly canRedo = $derived(this.of === plc.activeProjectId && this.future.length > 0);

  private async put(texts: SceneTexts) {
    const { plant } = this.texts;
    if (plc.activeProjectId === null || !plc.setScene(plc.activeProjectId, texts.plant, texts.hmi)) return;
    if (plant !== texts.plant) await this.onPlant();
  }

  async set(texts: SceneTexts, kind = "") {
    const now = this.texts;
    if (texts.plant === now.plant && texts.hmi === now.hmi) return;
    if (this.of !== plc.activeProjectId) {
      this.of = plc.activeProjectId;
      this.past = [];
      this.kind = "";
    }
    if (!kind || kind !== this.kind || !this.past.length) this.past = [...this.past.slice(1 - STEPS), now];
    this.kind = kind;
    this.future = [];
    await this.put(texts);
  }

  async undo() {
    const to = this.past.at(-1);
    if (!this.canUndo || !to) return;
    this.future = [...this.future, this.texts];
    this.past = this.past.slice(0, -1);
    this.kind = "";
    await this.put(to);
  }

  async redo() {
    const to = this.future.at(-1);
    if (!this.canRedo || !to) return;
    this.past = [...this.past, this.texts];
    this.future = this.future.slice(0, -1);
    this.kind = "";
    await this.put(to);
  }

  // -- what an AI client has saved ------------------------------------------------

  private asking = false;

  /** Offers what a client has saved for the open project. Another one is asked about when it is open. */
  async follow(waiting: [project: string, revision: string][]) {
    if (this.asking) return;
    this.asking = true;
    try {
      const open = plc.activeProjectId;
      if (this.offered && !waiting.some(([id, to]) => id === open && to === this.offered?.to)) this.offered = null;
      if (open !== null && waiting.some(([id]) => id === open)) await this.look(open);
    } finally {
      this.asking = false;
    }
  }

  private async look(id: string) {
    const mine = this.texts;
    const res = await api.s7SceneOffered(id, mine.plant, mine.hmi);
    // The user may have opened another one in the meantime; the next look asks again.
    if (res.ok && res.data && id === plc.activeProjectId) this.offered = res.data;
  }

  private async take(id: string, offer: S7Offered) {
    const { plant, hmi } = this.texts;
    await this.set(offer.texts);
    const what = [plant !== offer.texts.plant ? t("sygnały i instalację") : "", hmi !== offer.texts.hmi ? t("wizualizację") : ""].filter(Boolean).join(t(" i "));
    if (what) plc.message = t("Klient MCP ({0}) zmienił {1}.", offer.client, what);
    await api.s7SceneClose(id, offer.to, true);
  }

  /** The user decides. */
  async decide(yes: boolean) {
    const { offered } = this;
    const id = plc.activeProjectId;
    this.offered = null;
    if (!offered || id === null) return;
    if (yes) return this.take(id, offered);
    await api.s7SceneClose(id, offered.to, false);
    // The CPU may have the machines of the client already.
    await this.onPlant();
  }
}

export const scene = new SceneStore();
