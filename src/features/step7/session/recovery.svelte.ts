/**
 * A copy of what is typed in S7 blocks and not applied yet, so that a crash does not take it away. The copy never goes
 * into the project by itself: after a start the user is asked, and what is restored is a draft again.
 */
import { t } from "../../../shared/i18n/index.svelte";
import { api } from "../../../shared/ipc/api";
import { plc } from "../../../shared/stores/plc.svelte";
import { settings } from "../../../shared/stores/settings.svelte";
import type { MirrorBody, MirrorItem } from "../../../shared/types/mirror";
import { mirror } from "../../mirror/mirror.svelte";
import { sessions } from "./sessions.svelte";

const SCHEMA = "plc-ladder-sim-drafts";

export interface Kept {
  project: string;
  projectName: string;
  kind: string;
  name: string;
  /** Of several CPUs, not the first one. */
  cpu?: string;
  /** The block from which the draft began, as a short sum. */
  base: string;
  at: string;
  body: MirrorBody;
}

/** Enough to tell whether a block is still the same; not a protection. */
export function sumOf(text: string): string {
  let sum = 5381;
  for (let i = 0; i < text.length; i++) sum = ((sum * 33) ^ text.charCodeAt(i)) >>> 0;
  return `${text.length}-${sum.toString(36)}`;
}

/** The drafts of a file; what is not one is left out. */
export function readDrafts(text: string | null): Kept[] {
  if (!text) return [];
  try {
    const file = JSON.parse(text) as { schema?: unknown; drafts?: unknown } | null;
    if (file?.schema !== SCHEMA || !Array.isArray(file.drafts)) return [];
    return (file.drafts as Array<Partial<Kept> | null>).filter(
      (d): d is Kept =>
        !!d && [d.project, d.projectName, d.kind, d.name, d.base, d.at].every((x) => typeof x === "string") && Array.isArray(d.body?.networks) && Array.isArray(d.body?.sections),
    );
  } catch {
    return [];
  }
}

const same = (a: Kept, b: Kept) => a.project === b.project && a.kind === b.kind && a.name === b.name && (a.cpu ?? "") === (b.cpu ?? "");

class Recovery {
  /** From the last run, not decided yet. They stay in the file until they are. */
  private found = $state.raw<Kept[]>([]);
  /** What the open question is about. */
  offered = $state.raw<Kept[]>([]);
  busy = $state(false);
  /** „Later” holds until the project is opened again. */
  private later = "";
  private ready = false;
  private failed = false;
  private writing: Promise<void> | null = null;
  private written: unknown[] = [];
  private times = new WeakMap<MirrorBody, string>();

  /** Whether something of the last run is still to be decided. */
  readonly waiting = $derived(this.found.length > 0);

  async start() {
    // A stand-in for the backend may not know it.
    if (typeof api.loadBlockDrafts !== "function") return;
    const res = await api.loadBlockDrafts();
    if (res.ok) this.found = readDrafts(res.data ?? null);
    else plc.problem = t("Nie odczytano kopii roboczej bloków: {0}", res.error);
    this.ready = true;
  }

  private list(drafts: boolean): Kept[] {
    const now = !drafts
      ? []
      : sessions.drafts.map(({ project, session }): Kept => {
          const at = this.times.get(session.body) ?? new Date().toISOString();
          this.times.set(session.body, at);
          const projectName = project === plc.projectId ? plc.projectName : (plc.projects.find((p) => p.id === project)?.name ?? "");
          return { project, projectName, kind: session.kind, name: session.name, cpu: session.cpu, base: sumOf(session.base), at, body: session.body };
        });
    // A block that is written anew has the newer draft.
    return [...now, ...this.found.filter((old) => !now.some((d) => same(d, old)))];
  }

  /** Writes the copy when something has changed since the last one. */
  async keep(drafts = settings.now.recovery): Promise<void> {
    if (!this.ready) return;
    await this.writing;
    const bodies: unknown[] = [...(drafts ? sessions.drafts.map((d) => d.session.body) : []), ...this.found.map((d) => d.body)];
    if (bodies.length === this.written.length && bodies.every((b, i) => b === this.written[i])) return;
    this.writing = this.write(bodies, this.list(drafts)).finally(() => (this.writing = null));
    await this.writing;
  }

  private async write(bodies: unknown[], drafts: Kept[]) {
    const res = await api.saveBlockDrafts(JSON.stringify({ schema: SCHEMA, version: 1, drafts }));
    if (res.ok) {
      this.written = bodies;
      this.failed = false;
    } else if (!this.failed) {
      // Told once, not every few seconds.
      this.failed = true;
      plc.problem = t("Kopia robocza bloków nie zapisuje się: {0}", res.error);
    }
  }

  /** The user closes the window and lets the edits go: only what was never decided stays. */
  abandon = () => this.keep(false);

  private itemOf = (d: Kept): MirrorItem | undefined => sessions.itemOf({ kind: d.kind, name: d.name, cpu: d.cpu ?? "" });

  /** A project is open: asks about its drafts, unless they are in it already. */
  async offer(project: string | null) {
    if (project !== this.later) this.later = "";
    if (!project || this.busy || this.later === project || this.offered.length) return;
    const mine = this.found.filter((d) => d.project === project);
    if (!mine.length) return;
    this.busy = true;
    try {
      const open: Kept[] = [];
      const done: Kept[] = [];
      for (const d of mine) {
        const item = this.itemOf(d);
        if (item) await mirror.load(item.id);
        const now = item && mirror.item(item.id)?.body;
        (now && JSON.stringify(now) === JSON.stringify(d.body) ? done : open).push(d);
      }
      if (done.length) this.found = this.found.filter((d) => !done.includes(d));
      if (plc.activeProjectId === project) this.offered = open;
    } finally {
      this.busy = false;
    }
  }

  postpone() {
    this.later = plc.activeProjectId ?? "";
    this.offered = [];
  }

  /** The user does not want them. */
  drop() {
    const gone = this.offered;
    this.found = this.found.filter((d) => !gone.includes(d));
    this.offered = [];
    void this.keep();
  }

  /** Makes drafts of them again. One whose block is gone stays in the file, so that nothing is lost in silence. */
  restore() {
    const back: string[] = [];
    const other: string[] = [];
    const missing: string[] = [];
    for (const d of this.offered) {
      const item = this.itemOf(d);
      const now = item && mirror.item(item.id)?.body;
      if (!item || !now || !sessions.can(item)) {
        missing.push(d.name);
        continue;
      }
      const session = sessions.open(item, now);
      if (sumOf(session.base) !== d.base) other.push(d.name);
      // One step, so Undo leads back to the block of the project.
      session.set(d.body);
      back.push(d.name);
      this.found = this.found.filter((x) => x !== d);
    }
    if (missing.length) this.later = plc.activeProjectId ?? "";
    this.offered = [];
    if (missing.length) plc.problem = t("Nie ma już bloków: {0}. Ich kopia robocza zostaje na dysku.", missing.join(", "));
    if (other.length) plc.problem = t("Bloki {0} zmieniły się od czasu kopii. Porównaj je, zanim je zastosujesz.", other.join(", "));
    if (back.length) plc.message = t("Odzyskano zmiany: {0}. Nie są jeszcze zastosowane.", back.join(", "));
    const first = back.length ? this.itemOf({ kind: "block", name: back[0]! } as Kept) : undefined;
    if (first) mirror.openItem(first);
    void this.keep();
  }
}

export const recovery = new Recovery();
