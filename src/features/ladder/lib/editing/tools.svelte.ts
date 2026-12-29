/** Replacing addresses, templates, shifted copies and the watch tables. */
import { listed } from "../../../../shared/lib/listed";
import { t } from "../../../../shared/i18n/index.svelte";
import { formatAddress } from "../../../../shared/ladder/address/addressFormat";
import type { ReplacePlan } from "../../../../shared/ladder/address/addressReplace";
import type { NewTag } from "../../../../shared/ladder/elementFields";
import { makeCopies } from "../../../../shared/ladder/shiftedCopies";
import type { CopyPlan } from "../../../../shared/ladder/shiftedCopies";
import { plc } from "../../../../shared/stores/plc.svelte";
import type { Address, PlcSymbol, Rung } from "../../../../shared/types";
import { symbolDraft } from "../../../symbols/symbolDraft.svelte";
import { trend } from "../../../watch/trend.svelte";
import { watchAddresses } from "../watchPick";
import { counted, networksText } from "./helpers";
import type { LadderDialog } from "./helpers";
import { tick } from "svelte";
import { Fields } from "./fields.svelte";

export class Tools extends Fields {
  // ── Larger commands ──────────────────────────────────────────────────────

  openDialog(dialog: LadderDialog) {
    if (this.blocked()) return;
    if (plc.activeProgram.kind === "main" && dialog !== "replace") return;
    this.inline = null;
    if (dialog === "copies" && this.sourceNetworks().length === 0) {
      plc.problem = t("Najpierw zaznacz sieć, która ma mieć kopie.");
      return;
    }
    this.dialog = dialog;
  }

  replaceAddress(plan: ReplacePlan, from: Address, to: Address, moveTag: boolean, inWatch: boolean) {
    if (this.blocked() || plan.error) return;
    const [old, next] = [formatAddress(from), formatAddress(to)];
    plc.replaceRungs(plan.changes);
    if (inWatch) {
      // T0 stands for the whole timer: its measured time gets the new number too.
      const [a, b] = [old, next].map((x) => x.match(/^([TC])V?(\d+)$/));
      const pairs =
        a && b && a[1] === b[1]
          ? ["", "V"].map((v) => [`${a[1]}${v}${a[2]}`, `${b[1]}${v}${b[2]}`] as const)
          : [[old, next] as const];
      for (const [was, is] of pairs) plc.replaceWatchAddress(was, is);
    }
    this.dialog = null;
    const done = t("Zamieniono {0} na {1}: {2}", old, next, counted(plan.places.length, t("miejsce"), t("miejsca"), t("miejsc")));
    plc.message = done;
    void this.finishReplace(moveTag ? plan.tag : null, to, done);
  }

  protected async finishReplace(tag: PlcSymbol | null, to: Address, done: string) {
    if (tag) {
      const error = await symbolDraft.moveTag(tag.id, to.area, to.index);
      plc.tell(error ? t("{0}. Tag {1} został na miejscu: {2}", done, tag.name, error) : t("{0}, razem z tagiem {1}", done, tag.name), !!error);
    }
    await this.load();
  }

  insertTemplate(name: string, rungs: Rung[], labels: Record<string, string>, tags: NewTag[]) {
    if (this.blocked()) return;
    if (plc.view !== "ladder") plc.setView("ladder");
    this.insertClip({ kind: "networks", rungs, labels }, name);
    this.dialog = null;
    void this.addTags(tags);
    void this.load();
  }

  insertCopies(plan: CopyPlan) {
    if (this.blocked() || plan.errors.length) return;
    // The copies go below the originals, whatever part of them was chosen.
    this.chosenNetworks = this.sourceNetworks().map((r) => r.id);
    const made = makeCopies(plan, plc.programs);
    this.insertNetworks(made);
    this.dialog = null;
    const numbers = made.renumbered.length ? t(" · nowe numery: {0}", listed(made.renumbered)) : "";
    plc.message = t("Dodano kopie: {0}{1}", networksText(made.content.length), numbers);
    void this.addSymbols(plan.tags);
    void this.load();
  }

  /** Show the signals of the selection in the open Watch table. */
  addToWatch(sectionId?: string, elements = this.chosenElements()) {
    if (elements.length === 0) {
      plc.problem = t("Najpierw zaznacz element lub nagłówek sieci.");
      return;
    }
    const addresses = watchAddresses(elements);
    if (addresses.length === 0) {
      plc.problem = t("Ten element nie ma żadnego adresu do obserwowania.");
      return;
    }
    const done = plc.addWatchAddresses(addresses, sectionId);
    if (!done) return;
    if (plc.watchDock === "hidden") plc.setWatchDock("docked", true);
    const old = done.skipped.length ? t(" · już były: {0}", done.skipped.join(", ")) : "";
    plc.message = done.added.length
      ? t("Dodano do Watch: {0}{1}", done.added.join(", "), old)
      : t("W tabeli Watch już są: {0}", done.skipped.join(", "));
    void this.showWatchSection(done.sectionId);
  }

  /** The signals of the selection on the time chart, and in Watch with it. */
  showOnChart(elements = this.chosenElements()) {
    this.addToWatch(undefined, elements);
    const addresses = watchAddresses(elements);
    if (addresses.length) trend.show(addresses);
  }

  protected async showWatchSection(id: string) {
    await tick();
    if (typeof document === "undefined") return;
    document.querySelector(`[data-watch-section="${id}"]`)?.scrollIntoView({ block: "nearest" });
  }
}
