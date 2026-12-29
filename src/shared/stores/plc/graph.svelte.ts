/** The programs of the project and the one that is open. */
import { validateProgramGraph } from "../../project/projectPrograms";
import type { LadderProgram, PlcProgramUnit } from "../../types";
import { watchTablesContent } from "../../project/watchTables";
import { normalizeProgram } from "./helpers";
import { PlcState } from "./state.svelte";

export class ProgramGraph extends PlcState {
  constructor() {
    super();
    this.watchSavedContent = watchTablesContent(this.watchTables);
    this.selectedWatchTableId = this.watchTables[0]?.id ?? null;
    this.activeProjectId = this.projectId;
    this.lastProjectId = this.projectId;
  }

  /** Currently edited program unit (Main or a user program). */
  get activeProgram(): PlcProgramUnit {
    return (
      this.programs.find((p) => p.id === this.activeProgramId) ??
      this.programs.find((p) => p.kind === "program") ??
      this.programs[0]!
    );
  }

  /** The active program's ladder — the existing editor/store API operates here. */
  get program(): LadderProgram {
    return this.activeProgram.program;
  }

  set program(value: LadderProgram) {
    const unit = this.programs.find((p) => p.id === this.activeProgramId) ?? this.programs[0];
    if (!unit) return;
    const next = normalizeProgram(value);
    unit.program = next;
    if (unit.kind === "program") {
      unit.name = next.name || unit.name;
      unit.description = next.description;
    }
  }

  get mainProgram(): PlcProgramUnit {
    return (
      this.programs.find((p) => p.kind === "main") ??
      this.programs.find((p) => p.id === this.mainProgramId) ??
      this.programs[0]!
    );
  }

  /** Validation errors of the Main call graph, updated reactively with edits. */
  readonly programGraphErrors: string[] = $derived(
    validateProgramGraph(this.programs, this.mainProgramId, this.controller === "siemens").errors,
  );

  get isMultiProgram(): boolean {
    return (
      this.programs.filter((p) => p.kind === "program").length > 1 ||
      this.mainProgram.calls.length !== 1
    );
  }

  protected syncProgramLadders() {
    for (const unit of this.programs) {
      unit.program.name = unit.name;
      unit.program.description = unit.description;
    }
  }
}
