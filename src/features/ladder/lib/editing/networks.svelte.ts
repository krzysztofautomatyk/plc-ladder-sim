/** Whole networks, and the question why something is off. */
import { t } from "../../../../shared/i18n/index.svelte";
import { createElement } from "../../../../shared/ladder/elements";
import { newId } from "../../../../shared/ladder/elements/_shared/id";
import { isCoilNode } from "../../../../shared/ladder/ladderEdit";
import { rungElements } from "../../../../shared/ladder/ladderPlace";
import { findElement } from "../../../../shared/ladder/whyOff";
import type { WhyPlace } from "../../../../shared/ladder/whyOff";
import { plc } from "../../../../shared/stores/plc.svelte";
import type { Rung } from "../../../../shared/types";
import { Tools } from "./tools.svelte";

export class Networks extends Tools {
  // ── Why is it off? ───────────────────────────────────────────────────────

  /** About the element, else the selected one, else the coil of the current network. */
  askWhy(id = this.selection.at(-1)) {
    const rung = plc.program.rungs.find((r) => r.id === (this.networks[0] ?? plc.selectedRungId));
    const all = rung ? rungElements(rung) : [];
    const about = id ?? (all.find(isCoilNode) ?? all.at(-1))?.id;
    if (!about || !this.element(about)) {
      plc.message = t("Najpierw zaznacz cewkę albo inny element.");
      return;
    }
    if (plc.view !== "ladder") plc.setView("ladder");
    this.inline = null;
    this.asked = [about];
  }

  closeWhy() {
    this.asked = [];
  }

  /** Go to an element that the answer names, and ask about that one. */
  followWhy(to: Pick<WhyPlace, "programId" | "elementId">) {
    this.showAsked([...this.asked, to.elementId]);
  }

  get canGoBack(): boolean {
    return this.asked.length > 1;
  }

  backWhy() {
    if (this.canGoBack) this.showAsked(this.asked.slice(0, -1));
  }

  protected showAsked(trail: string[]) {
    const id = trail.at(-1)!;
    const spot = findElement(plc.programs, id);
    if (!spot) return;
    this.collapsed.delete(spot.rung.id);
    plc.jumpToRung(spot.unit.id, spot.rung.id, id);
    this.asked = trail;
    this.select(id);
  }

  // ── Networks ─────────────────────────────────────────────────────────────

  addNetwork(where: "above" | "below" = "below", rungId = plc.selectedRungId) {
    if (this.blocked()) return;
    if (plc.view !== "ladder") plc.setView("ladder");
    const rungs = this.rungs;
    const ref = rungs.findIndex((r) => r.id === rungId);
    const at = ref < 0 ? rungs.length : where === "above" ? ref : ref + 1;
    const contact = this.newContact();
    const rung: Rung = {
      id: newId("rung"),
      comment: "",
      enabled: true,
      or_branches: [],
      elements: [contact, createElement("coil")],
    };
    this.apply([...rungs.slice(0, at), rung, ...rungs.slice(at)]);
    this.select(contact.id);
    plc.message = t("Dodano Network {0}", at + 1);
    this.editFirstField(contact);
  }

  toggleCollapsed(rungId: string) {
    if (!this.collapsed.delete(rungId)) this.collapsed.add(rungId);
  }

  collapseAll(collapse: boolean) {
    for (const r of plc.program.rungs) {
      if (collapse) this.collapsed.add(r.id);
      else this.collapsed.delete(r.id);
    }
  }

  /** Go to the next fault after the current network. */
  showNextIssue() {
    if (this.issues.length === 0) return;
    const here = this.issues.findIndex((i) => i.rungId === plc.selectedRungId && (!i.elementId || this.selected.has(i.elementId)));
    const issue = this.issues[(here + 1) % this.issues.length]!;
    this.collapsed.delete(issue.rungId);
    plc.jumpToRung(issue.programId, issue.rungId, issue.elementId);
    if (issue.elementId && this.element(issue.elementId)) this.select(issue.elementId);
    else this.target(issue.rungId);
    plc.message = t("Network {0}: {1}", issue.network, issue.text);
  }
}
