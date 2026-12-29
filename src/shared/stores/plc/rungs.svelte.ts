/** Networks and their elements: adding, moving, editing. */
import { t } from "../../i18n/index.svelte";
import { createElement } from "../../ladder/elements";
import { withFreeInstanceNumber } from "../../ladder/instanceNumbers";
import { addToParallelBranch, insertBeforeCoils } from "../../ladder/ladderEdit";
import { canMoveInRung, findInRung, moveInRung } from "../../ladder/ladderMove";
import type { MoveDir } from "../../ladder/ladderMove";
import { uid } from "../../samples/demoProgram";
import type { LadderElement, PaletteKind, Rung } from "../../types";
import { ensureOr, isCoilKind } from "./helpers";
import { Programs } from "./programs.svelte";

export class Rungs extends Programs {
  addRung() {
    const r: Rung = {
      id: uid("rung"),
      comment: t("New rung"),
      enabled: true,
      or_branches: [],
      elements: [
        {
          type: "contact_no",
          id: uid("c"),
          address: { area: "discrete", index: 0 },
        },
        {
          type: "coil",
          id: uid("q"),
          address: { area: "coil", index: 0 },
        },
      ],
    };
    this.program = {
      ...this.program,
      rungs: [...this.program.rungs, r],
    };
    this.selectedRungId = r.id;
  }

  removeRung(id: string) {
    this.program = {
      ...this.program,
      rungs: this.program.rungs.filter((r) => r.id !== id),
    };
    if (this.selectedRungId === id) {
      this.selectedRungId = null;
      this.selectedBranch = null;
      this.selectedParallel = null;
    }
  }

  addElement(rungId: string, kind: PaletteKind) {
    if (kind === "or_branch") {
      this.addOrBranch(rungId);
      return;
    }
    const el = withFreeInstanceNumber(createElement(kind), this.program);
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        return { ...rr, elements: insertBeforeCoils(rr.elements, el) };
      }),
    };
  }

  addOrBranch(rungId: string) {
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        return {
          ...rr,
          or_branches: [
            ...rr.or_branches,
            [
              {
                type: "contact_no",
                id: uid("or"),
                address: { area: "discrete", index: 0 },
              },
            ],
          ],
        };
      }),
    };
  }

  addToOrBranch(rungId: string, branchIdx: number, kind: PaletteKind) {
    // Coils and OR-branch tokens never belong inside a parallel contact branch.
    if (kind === "or_branch" || isCoilKind(kind)) return;
    const el = withFreeInstanceNumber(createElement(kind), this.program);
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        return {
          ...rr,
          or_branches: rr.or_branches.map((b, i) =>
            i === branchIdx ? [...b, el] : b
          ),
        };
      }),
    };
  }

  /**
   * Unified ladder move (left/right/up/down) — matches canvas layout:
   *   [leading OR] → [series / inline parallel] → [coils]
   *
   * Hints: selected OR/∥ branch receives an element that enters from series.
   */
  moveInRung(rungId: string, elementId: string, dir: MoveDir) {
    // null = no branch selected → new bottom OR row; number = AND into that row
    const opts = {
      orBranchHint: this.selectedBranch,
      parBranchHint: this.selectedParallel?.branch ?? null,
      parGroupHint: this.selectedParallel?.groupId ?? null,
    };
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) => {
        if (r.id !== rungId) return r;
        const rr = ensureOr(r);
        const before = { elements: rr.elements, or_branches: rr.or_branches };
        const moved = moveInRung(rr.elements, rr.or_branches, elementId, dir, opts);
        if (!moved) return r;
        const changed =
          JSON.stringify(moved.elements) !== JSON.stringify(before.elements) ||
          JSON.stringify(moved.or_branches) !== JSON.stringify(before.or_branches);
        if (changed) {
          const from = findInRung(before.elements, before.or_branches, elementId)?.kind;
          const to = findInRung(moved.elements, moved.or_branches, elementId)?.kind;
          this.message =
            from === to
              ? t("Przesunięto")
              : to === "series"
                ? t("Przeniesiono z gałęzi do głównego szeregu")
                : t("Przeniesiono do gałęzi równoległej");
        }
        return { ...rr, elements: moved.elements, or_branches: moved.or_branches };
      }),
    };
  }

  /** Whether a direction is available for the element (for button enable state). */
  canMoveInRung(rungId: string, elementId: string, dir: MoveDir): boolean {
    const r = this.program.rungs.find((x) => x.id === rungId);
    if (!r) return false;
    const rr = ensureOr(r);
    return canMoveInRung(rr.elements, rr.or_branches, elementId, dir, {
      orBranchHint: this.selectedBranch,
      parBranchHint: this.selectedParallel?.branch ?? null,
      parGroupHint: this.selectedParallel?.groupId ?? null,
    });
  }

  openElementEditor(rungId: string, element: LadderElement, orBranch: number | null = null) {
    this.editingRungId = rungId;
    this.selectedRungId = rungId;
    // Selecting the branch while editing makes the next insert/move do AND into it
    if (orBranch != null) {
      this.selectedBranch = orBranch;
      this.selectedParallel = null;
    } else {
      const r = this.program.rungs.find((x) => x.id === rungId);
      if (r) {
        const loc = findInRung(r.elements ?? [], r.or_branches ?? [], element.id);
        if (loc?.kind === "or") {
          this.selectedBranch = loc.branch;
          this.selectedParallel = null;
        } else if (loc?.kind === "par") {
          this.selectedBranch = null;
          this.selectedParallel = { groupId: loc.groupId, branch: loc.branch };
        }
      }
    }
    try {
      this.editingElement = JSON.parse(JSON.stringify(element)) as LadderElement;
    } catch {
      this.editingElement = { ...element } as LadderElement;
    }
    this.dialogOpen = true;
  }

  closeElementEditor() {
    this.dialogOpen = false;
    this.editingElement = null;
    this.editingRungId = null;
  }

  /** Return the target rung id, creating + selecting a network when none exists. */
  protected ensureTargetRung(): string {
    let id =
      this.selectedRungId ??
      this.program.rungs[this.program.rungs.length - 1]?.id ??
      null;
    if (!id) {
      this.addRung();
      id = this.program.rungs[this.program.rungs.length - 1]?.id ?? null;
    }
    if (id) this.selectedRungId = id;
    return id ?? "";
  }

  /** Insert an instruction (or a parallel branch) at the current target. */
  insertInstruction(kind: PaletteKind) {
    if (this.view !== "ladder") this.setView("ladder");
    const rungId = this.ensureTargetRung();
    if (!rungId) return;

    if (kind === "or_branch") {
      this.addOrBranch(rungId);
      const r = this.program.rungs.find((x) => x.id === rungId);
      this.selectedBranch = r ? r.or_branches.length - 1 : null;
      this.selectedParallel = null;
      this.message = t("Added parallel OR branch — pick the next contact");
      return;
    }

    if (isCoilKind(kind)) {
      // Coils are outputs — always to the series output rail.
      this.addElement(rungId, kind);
      this.message = t("Coil added on the output rail");
      return;
    }

    if (this.selectedParallel) {
      const { groupId, branch } = this.selectedParallel;
      const el = withFreeInstanceNumber(createElement(kind), this.program);
      this.program = {
        ...this.program,
        rungs: this.program.rungs.map((r) =>
          r.id === rungId
            ? { ...ensureOr(r), elements: addToParallelBranch(r.elements, groupId, branch, el) }
            : r
        ),
      };
      this.message = t("Inserted {0} into parallel branch ∥{1}", kind, branch);
      return;
    }

    if (this.selectedBranch != null) {
      this.addToOrBranch(rungId, this.selectedBranch, kind);
      this.message = t("Inserted {0} into OR{1}", kind, this.selectedBranch);
    } else {
      this.addElement(rungId, kind);
      this.message = t("Inserted {0}", kind);
    }
  }

  /** New networks for some programs in one step, so one Undo takes them back. */
  replaceRungs(changes: ReadonlyMap<string, Rung[]>) {
    this.programs = this.programs.map((p) => {
      const rungs = changes.get(p.id);
      return rungs ? { ...p, program: { ...p.program, rungs } } : p;
    });
  }
}
