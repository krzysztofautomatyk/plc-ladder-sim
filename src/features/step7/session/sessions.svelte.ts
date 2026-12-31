/** The blocks of the open project that are being written, and their way into the project. */
import { SvelteMap } from "svelte/reactivity";
import { perLanguage, t } from "../../../shared/i18n/index.svelte";
import { api } from "../../../shared/ipc/api";
import { plc } from "../../../shared/stores/plc.svelte";
import { unsaved } from "../../../shared/stores/unsaved.svelte";
import type { BlockDraft, EditedBlock, MirrorBody, MirrorItem } from "../../../shared/types/mirror";
import type { S7Change } from "../../../shared/types/s7";
import { mirror } from "../../mirror/mirror.svelte";
import { s7 } from "../../sim7/s7.svelte";
import { changeText, reasonText } from "../../sim7/words";
import { emptyBody } from "../model/edit";
import { Session } from "./session.svelte";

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

/** The kind of an empty body for an item. */
const shapeOf = (item: MirrorItem) => (item.kind === "type" ? "UDT" : item.class?.endsWith("DB") ? "DB" : (item.class ?? "FC"));

class Sessions {
  private all = new SvelteMap<string, Session>();
  busy = $state(false);
  /** Each change of the project gives it a new number, so they go one after the other. */
  private line: Promise<unknown> = Promise.resolve();

  /** The same name in another project is another block. */
  private prefix = () => `${plc.activeProjectId ?? ""}|`;
  private key = (item: { kind: string; name: string }) => `${this.prefix()}${item.kind}|${item.name}`;

  /** Whether it can be changed here: not what belongs to the system, to a password or to an FB. */
  can(item: MirrorItem | undefined): boolean {
    return !!item && (item.kind === "block" || item.kind === "type") && !item.protected && item.class !== "InstanceDB";
  }

  of(item: MirrorItem | undefined): Session | null {
    return (item && this.all.get(this.key(item))) ?? null;
  }
  /** The one of the block that is looked at. */
  get current(): Session | null {
    return mirror.current === null || plc.view !== "mirror" ? null : this.of(mirror.items.get(mirror.current));
  }

  open(item: MirrorItem, body: MirrorBody | undefined): Session {
    const key = this.key(item);
    const known = this.all.get(key);
    const now = body ?? emptyBody(shapeOf(item), (item.language ?? "SCL").replace("F_", ""));
    if (known) {
      if (body) known.meet(body);
      return known;
    }
    const session = new Session(item.kind, item.name, now);
    this.all.set(key, session);
    return session;
  }

  private get here(): Session[] {
    return [...this.all].filter(([key]) => key.startsWith(this.prefix())).map(([, s]) => s);
  }
  get dirty(): Session[] {
    return this.here.filter((s) => s.dirty);
  }
  itemOf = (session: Session) => [...mirror.items.values()].find((i) => i.kind === session.kind && i.name === session.name);
  isDirty = (id: number) => !!this.of(mirror.items.get(id))?.dirty;

  /** Throws the draft away. */
  discard(item: MirrorItem | undefined) {
    if (item) this.all.delete(this.key(item));
  }
  discardAll() {
    this.all.clear();
  }
  /** Also the drafts of projects that are not open now. */
  get anyDirty(): boolean {
    return [...this.all.values()].some((s) => s.dirty);
  }

  private queue<T>(work: () => Promise<T>): Promise<T> {
    const next = this.line.then(async () => {
      this.busy = true;
      try {
        return await work();
      } finally {
        this.busy = false;
      }
    });
    this.line = next.catch(() => undefined);
    return next;
  }

  private async send(draft: BlockDraft): Promise<EditedBlock | null> {
    const res = await api.tiaEdit(mirror.id, draft);
    if (res.ok && res.data) return res.data;
    plc.problem = said(res.error);
    return null;
  }

  /** Puts the changed project in; a CPU that is simulated and stands still gets the new program from the start. */
  private async take({ archived, item }: Pick<EditedBlock, "archived" | "item">, change: S7Change | null = null) {
    const loaded = s7.on;
    const running = s7.running;
    mirror.replace(archived.id, archived.mirror);
    const known = change && s7.changed(change);
    mirror.forget();
    await mirror.load(item);
    if (known) await known;
    else if (loaded) await s7.reload(running);
  }

  /** For what is done to the project already: the CPU goes on with it or, if it cannot, begins anew. */
  private async follow(done: Pick<EditedBlock, "archived" | "item">) {
    const { online } = s7;
    const change = online ? await s7.change(done.archived.id) : null;
    const good = change && !change.refused.length;
    await this.take(done, good ? change : null);
    if (online && !good) plc.message = t("Sterownik wczytał program od nowa: zmienne mają wartości początkowe.");
  }

  /** Blocks went to TIA Portal; the project has them now as they are there. */
  settle(archived: EditedBlock["archived"], item: number): Promise<void> {
    return this.queue(() => this.follow({ archived, item }));
  }

  /**
   * Takes a draft into the project. A CPU that runs goes on with it at once, or keeps its program: then the project
   * keeps the old block too, and the draft says why. With `restart` the CPU begins anew instead.
   */
  apply(session: Session | null = this.current, restart = false): Promise<boolean> {
    if (!session) return Promise.resolve(false);
    return this.queue(async () => {
      if (!session.dirty) return true;
      const item = this.itemOf(session);
      if (!item) {
        plc.problem = said(`NO_BLOCK: ${session.name}`);
        return false;
      }
      const { body } = session;
      const done = await this.send({
        id: item.id,
        cpu: 0,
        kind: item.kind,
        name: item.name,
        group: item.group,
        class: item.class ?? "",
        number: item.number,
        language: item.language ?? "",
        body: $state.snapshot(body) as MirrorBody,
      });
      if (!done) return false;
      session.refused = [];
      let change: S7Change | null = null;
      if (s7.online && !restart) {
        change = await s7.change(done.archived.id);
        if (!change) return false;
        if (change.refused.length) {
          session.refused = change.refused;
          plc.problem = t("Nie zastosowano bloku {0}. Sterownik działa na poprzedniej wersji: {1}", item.name, reasonText(change.refused[0]!));
          return false;
        }
      }
      session.kept(body, done.notes);
      await this.take(done, change);
      if (change) plc.message = [t("Blok {0} zastosowany bez zatrzymania sterownika.", item.name), ...changeText(change)].join(" ");
      else plc.message = done.notes.length ? t("Blok {0} zapisany. Symulator nie rozumie {1} miejsc.", item.name, done.notes.length) : t("Blok {0} zapisany.", item.name);
      return true;
    });
  }

  /** Every draft of the open project, for „Save project”. */
  async applyAll(): Promise<boolean> {
    for (const session of this.dirty) if (!(await this.apply(session))) return false;
    return true;
  }

  /** A new block; it is opened unless `quiet`. */
  create(kind: "OB" | "FB" | "FC" | "DB" | "UDT", name: string, language: string, of = "", quiet = false): Promise<boolean> {
    return this.queue(async () => {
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
      await this.follow(done);
      const item = mirror.items.get(done.item);
      if (item && !quiet) mirror.openItem(item);
      return true;
    });
  }

  /** Back to what TIA Portal has; a block that was made here goes away. */
  revert(item: MirrorItem): Promise<void> {
    return this.queue(async () => {
      const res = await api.tiaRevert(mirror.id, item.id);
      if (!res.ok || !res.data) return void (plc.problem = said(res.error));
      this.discard(item);
      await this.follow(res.data);
    });
  }
}

export const sessions = new Sessions();
unsaved.register("blocks", { get label() { return t("Bloki sterownika S7"); }, isDirty: () => sessions.anyDirty, reload: () => sessions.discardAll(), save: () => sessions.applyAll() });
