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
  /** Two CPUs of a project can have blocks of the same name. */
  private cpuName(id: number): string {
    const at = mirror.cpuOf(id);
    return at ? (mirror.cpuNames[at] ?? "") : "";
  }
  private key = (item: MirrorItem) => `${this.prefix()}${item.kind}|${item.name}|${this.cpuName(item.id)}`;

  /** Whether it can be changed here: not what belongs to the system, to a password or to an FB. */
  can(item: MirrorItem | undefined): boolean {
    return !!item && ["block", "type", "tags"].includes(item.kind) && !item.protected && item.class !== "InstanceDB";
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
    const session = new Session(item.kind, item.name, now, this.cpuName(item.id));
    this.all.set(key, session);
    return session;
  }

  private get here(): Session[] {
    return [...this.all].filter(([key]) => key.startsWith(this.prefix())).map(([, s]) => s);
  }
  get dirty(): Session[] {
    return this.here.filter((s) => s.dirty);
  }
  itemOf = (session: Pick<Session, "kind" | "name" | "cpu">) => [...mirror.items.values()].find((i) => i.kind === session.kind && i.name === session.name && this.cpuName(i.id) === session.cpu);
  isDirty = (id: number) => !!this.of(mirror.items.get(id))?.dirty;

  /** Throws the draft away. */
  discard(item: MirrorItem | undefined) {
    if (item) this.all.delete(this.key(item));
  }
  discardAll() {
    this.all.clear();
  }
  /** Every draft with the project it belongs to. */
  get drafts(): Array<{ project: string; session: Session }> {
    return [...this.all].filter(([, s]) => s.dirty).map(([key, session]) => ({ project: key.slice(0, key.indexOf("|")), session }));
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
  private async take(archived: EditedBlock["archived"], items: number[], change: S7Change | null = null) {
    const { cpu } = s7;
    const running = s7.status?.state === "run";
    mirror.replace(archived.id, archived.mirror);
    const known = change && s7.changed(change);
    mirror.forget();
    await Promise.all(items.map((item) => mirror.load(item)));
    if (known) await known;
    else if (cpu >= 0) await s7.reload(running, cpu);
  }

  /** For what is done to the project already: the CPU goes on with it or, if it cannot, begins anew. */
  private async follow(done: Pick<EditedBlock, "archived" | "item">) {
    const { online } = s7;
    const change = online ? await s7.change(done.archived.id) : null;
    const good = change && !change.refused.length;
    await this.take(done.archived, [done.item], good ? change : null);
    if (online && !good) plc.message = t("Sterownik wczytał program od nowa: zmienne mają wartości początkowe.");
  }

  /** Blocks went to TIA Portal; the project has them now as they are there. */
  settle(archived: EditedBlock["archived"], item: number): Promise<void> {
    return this.queue(() => this.follow({ archived, item }));
  }

  /**
   * Takes drafts into the project as one change: all of them, or none. A CPU that runs goes on with them at once, or
   * keeps its program: then the project keeps the old blocks too, and the drafts say why. With `restart` the CPU
   * begins anew instead.
   */
  private put(pick: () => Session[], restart: boolean): Promise<boolean> {
    return this.queue(async () => {
      const mine = pick().filter((s) => s.dirty);
      if (!mine.length) return true;
      const drafts: BlockDraft[] = [];
      for (const session of mine) {
        const item = this.itemOf(session);
        if (!item) {
          plc.problem = said(`NO_BLOCK: ${session.name}`);
          return false;
        }
        const { id, kind, name, group, number } = item;
        const body = $state.snapshot(session.body) as MirrorBody;
        drafts.push({ id, cpu: mirror.cpuOf(id), kind, name, group, class: item.class ?? "", number, language: item.language ?? "", body });
      }
      const bodies = mine.map((s) => s.body);
      const one = drafts.length === 1 ? drafts[0]! : null;
      const res = one ? await api.tiaEdit(mirror.id, one) : await api.tiaEditAll(mirror.id, drafts);
      if (!res.ok || !res.data) {
        plc.problem = said(res.error);
        return false;
      }
      const { archived, notes } = res.data;
      const items = "items" in res.data ? res.data.items : [res.data.item];
      const names = mine.map((s) => s.name).join(", ");
      for (const session of mine) session.refused = [];
      let change: S7Change | null = null;
      if (s7.online && !restart) {
        change = await s7.change(archived.id);
        if (!change) return false;
        if (change.refused.length) {
          for (const session of mine) {
            session.refused = change.refused;
            session.together = !one;
          }
          const why = reasonText(change.refused[0]!);
          plc.problem = one
            ? t("Nie zastosowano bloku {0}. Sterownik działa na poprzedniej wersji: {1}", one.name, why)
            : t("Nie zastosowano żadnego z bloków: {0}. Sterownik działa na poprzedniej wersji: {1}", names, why);
          return false;
        }
      }
      mine.forEach((session, i) => session.kept(bodies[i]!, notes.filter((n) => n.item === items[i])));
      await this.take(archived, items, change);
      const text = one
        ? change
          ? t("Blok {0} zastosowany bez zatrzymania sterownika.", names)
          : t("Blok {0} zapisany.", names)
        : change
          ? t("Bloki zastosowane razem, bez zatrzymania sterownika: {0}.", names)
          : t("Bloki zapisane razem: {0}.", names);
      const not = change || !notes.length ? [] : [t("Symulator nie rozumie {0} miejsc.", notes.length)];
      plc.message = [text, ...(change ? changeText(change) : not)].join(" ");
      return true;
    });
  }

  apply(session: Session | null = this.current, restart = false): Promise<boolean> {
    return session ? this.put(() => [session], restart) : Promise.resolve(false);
  }

  /** Every draft of the open project, also for „Save project”. */
  applyAll(restart = false): Promise<boolean> {
    return this.put(() => this.dirty, restart);
  }

  /** A new block; it is opened unless `quiet`. */
  create(kind: "OB" | "FB" | "FC" | "DB" | "UDT", name: string, language: string, of = "", quiet = false, place = { cpu: mirror.cpu, group: "" }): Promise<boolean> {
    return this.queue(async () => {
      const done = await this.send({
        id: null,
        cpu: place.cpu,
        kind: kind === "UDT" ? "type" : "block",
        name,
        group: place.group,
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
