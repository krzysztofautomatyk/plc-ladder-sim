/** The block that is being changed: a draft beside the import, with a way back. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";
import { api } from "../../../shared/ipc/api";
import { plc } from "../../../shared/stores/plc.svelte";
import { s7 } from "../../sim7/s7.svelte";
import type { S7Note } from "../../../shared/types/s7";
import { emptyBody, type BlockDraft, type EditedBlock } from "./edit";
import { mirror } from "../mirror.svelte";
import type { MirrorBody, MirrorItem } from "../../../shared/types/mirror";

const ERRORS = perLanguage((): Record<string, string> => ({
  NAME_TAKEN: t("Ta nazwa jest już zajęta"),
  BAD_NAME: t("Tak nie można nazwać bloku"),
  READ_ONLY: t("Tego bloku nie można zmieniać"),
  NO_BLOCK: t("Nie ma już takiego bloku"),
}));
const said = (error: string | null | undefined) => {
  const [code = "", ...rest] = (error ?? "").split(": ");
  return ERRORS()[code] ? `${ERRORS()[code]}: ${rest.join(": ")}` : error || t("Nieznany błąd");
};

class Editor {
  /** The block that is open for changes. A new import gives new numbers, so its name counts. */
  private of = $state.raw<{ kind: string; name: string } | null>(null);
  readonly item = $derived.by(() => {
    const { of } = this;
    return of ? ([...mirror.items.values()].find((i) => i.kind === of.kind && i.name === of.name)?.id ?? 0) : 0;
  });
  body = $state.raw<MirrorBody | null>(null);
  notes = $state.raw<S7Note[]>([]);
  busy = $state(false);
  private before = $state.raw<MirrorBody[]>([]);
  private after = $state.raw<MirrorBody[]>([]);
  readonly dirty = $derived(this.before.length > 0);
  readonly canRedo = $derived(this.after.length > 0);

  /** Whether the editor can change it: not what belongs to the system or to a password. */
  can(item: MirrorItem | undefined): boolean {
    return !!item && (item.kind === "block" || item.kind === "type") && !item.protected;
  }

  /** A draft of another block is not thrown away by the way. */
  private free(): boolean {
    if (this.dirty && this.of) plc.message = t("Najpierw zastosuj albo porzuć zmiany w bloku {0}.", this.of.name);
    return !this.dirty;
  }

  open(item: MirrorItem, body: MirrorBody | undefined) {
    if (!this.free()) return;
    const kind = item.kind === "type" ? "UDT" : item.class?.endsWith("DB") ? "DB" : (item.class ?? "FC");
    this.of = { kind: item.kind, name: item.name };
    this.last = "";
    this.body = body ?? emptyBody(kind, (item.language ?? "SCL").replace("F_", ""));
    this.notes = [];
    this.before = [];
    this.after = [];
  }

  close() {
    this.of = null;
    this.body = null;
    this.before = [];
    this.after = [];
  }

  /** Takes a change; several of one kind in a row, such as typing, are one step back. */
  private last = "";
  set(body: MirrorBody, kind = "") {
    if (!this.body || body === this.body) return;
    if (!kind || kind !== this.last || !this.before.length) this.before = [...this.before.slice(-99), this.body];
    this.last = kind;
    this.after = [];
    this.body = body;
  }

  undo() {
    const last = this.before.at(-1);
    if (!last || !this.body) return;
    this.after = [this.body, ...this.after];
    this.before = this.before.slice(0, -1);
    this.body = last;
    this.last = "";
  }

  redo() {
    const [next, ...rest] = this.after;
    if (!next || !this.body) return;
    this.before = [...this.before, this.body];
    this.after = rest;
    this.body = next;
    this.last = "";
  }

  private async send(draft: BlockDraft): Promise<EditedBlock | null> {
    this.busy = true;
    const res = await api.tiaEdit(mirror.id, draft);
    this.busy = false;
    if (!res.ok || !res.data) {
      plc.message = said(res.error);
      return null;
    }
    return res.data;
  }

  /** Puts the draft into the project; a CPU that is simulated gets the new program. */
  private async take(done: EditedBlock) {
    const loaded = s7.on;
    const running = s7.running;
    mirror.replace(done.archived.id, done.archived.mirror);
    mirror.forget();
    await mirror.load(done.item);
    this.notes = done.notes;
    if (loaded) await s7.reload(running);
  }

  async apply(): Promise<boolean> {
    const item = mirror.items.get(this.item);
    if (!item || !this.body) return false;
    const done = await this.send({
      id: item.id,
      cpu: 0,
      kind: item.kind,
      name: item.name,
      group: item.group,
      class: item.class ?? "",
      number: item.number,
      language: item.language ?? "",
      body: $state.snapshot(this.body) as MirrorBody,
    });
    if (!done) return false;
    await this.take(done);
    this.before = [];
    this.after = [];
    plc.message = done.notes.length ? t("Blok {0} zapisany. Symulator nie rozumie {1} miejsc.", item.name, done.notes.length) : t("Blok {0} zapisany.", item.name);
    return true;
  }

  async create(kind: "OB" | "FB" | "FC" | "DB" | "UDT", name: string, language: string, of = ""): Promise<boolean> {
    if (!this.free()) return false;
    const done = await this.send({
      id: null,
      cpu: 0,
      kind: kind === "UDT" ? "type" : "block",
      name,
      group: "",
      class: kind === "DB" ? (of ? "InstanceDB" : "GlobalDB") : kind === "UDT" ? "" : kind,
      number: 0,
      language: kind === "DB" ? "DB" : kind === "UDT" ? "" : language,
      body: emptyBody(kind, language, of),
    });
    if (!done) return false;
    await this.take(done);
    const item = mirror.items.get(done.item);
    if (item) {
      mirror.openItem(item);
      if (!of) this.open(item, mirror.item(done.item)?.body);
    }
    return true;
  }

  /** Back to what TIA Portal has; a block that was made here goes away. */
  async revert(id: number) {
    this.busy = true;
    const res = await api.tiaRevert(mirror.id, id);
    this.busy = false;
    if (!res.ok || !res.data) return void (plc.message = said(res.error));
    this.close();
    await this.take(res.data);
  }
}

export const editor = new Editor();
