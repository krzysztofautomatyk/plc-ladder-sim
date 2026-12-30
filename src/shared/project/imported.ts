/** Whether a project has a program for an S7: its main program names the import then. */
import type { PlcProgramUnit } from "../types";

/** Its name in the metadata of the main program; `src-tauri/src/files.rs` reads it too. */
export const MIRROR = "tia:mirror";
export const importOf = (main: PlcProgramUnit | undefined): string => main?.program.metadata?.[MIRROR] ?? "";
