/** The changed blocks of an import on their way back into the project of TIA Portal. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { sessions } from "../step7/session/sessions.svelte";
import { tia } from "./tia.svelte";

class Blocks {
  /** The ones that stay here; everything else that was changed goes. */
  private left = $state.raw(new Set<string>());

  /** What was changed or made here for the chosen CPU. */
  get changed() {
    const cpus = (mirror.index?.cpus ?? []).filter((c) => !tia.cpu || c.name === tia.cpu);
    return cpus.flatMap((c) => c.items).filter((i) => i.edited || sessions.of(i)?.dirty);
  }
  /** Data types go through a source file, in TIA Portal itself. */
  can = (item: { kind: string }) => item.kind === "block";
  goes = (item: { kind: string; name: string }) => this.can(item) && !this.left.has(item.name);
  get chosen(): number[] {
    return this.changed.filter(this.goes).map((i) => i.id);
  }

  /** Another choice is another plan. */
  toggle(name: string) {
    const left = new Set(this.left);
    if (!left.delete(name)) left.add(name);
    this.left = left;
    tia.preview = null;
  }

  /** Begins with one block, or with all that were changed. */
  async open(only = "") {
    if (tia.busy) return;
    tia.open("blocks");
    this.left = new Set(only ? this.changed.map((i) => i.name).filter((name) => name !== only) : []);
    plc.setView("tia");
    if (!tia.status) await tia.refresh();
  }

  async plan() {
    const { target } = tia;
    if (!target) return;
    tia.forget();
    // What is still being written belongs to the block.
    if (!(await sessions.applyAll())) {
      tia.error = t("Nie zapisano wszystkich bloków. Popraw je i pokaż plan jeszcze raz.");
      return;
    }
    const { id } = mirror;
    const { chosen } = this;
    tia.preview = await tia.run(t("Porównywanie z TIA Portal"), () => api.tiaPlanBlocks(id, chosen, target));
  }

  async send(save: boolean, keepOld = true): Promise<boolean> {
    const { target, preview } = tia;
    const { chosen } = this;
    const { id } = mirror;
    if (!target || !preview || !chosen.length) return false;
    tia.note("title", t("Wysyłanie bloków do {0} / {1}", preview.project, target.cpu));
    const done = await tia.run(t("Przenoszenie do TIA Portal"), () => api.tiaSendBlocks(id, chosen, target, preview.hash, save, keepOld));
    tia.preview = null;
    tia.finish(done?.result ?? null);
    // Another project can have been opened meanwhile.
    if (done && mirror.id === id) await sessions.settle(done.archived, mirror.current ?? chosen[0]!);
    return !!done;
  }
}

export const blocks = new Blocks();
