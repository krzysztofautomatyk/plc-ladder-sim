/** What the open project keeps beside its programs: texts in the metadata of its main program. */
import { plc } from "./plc.svelte";

export const readMeta = (key: string): string => plc.mainProgram.program.metadata?.[key] ?? "";

/** An empty text takes the entry away. The project is written down at once, as the user changes no program with it. */
export function keepMeta(key: string, text: string): void {
  const main = plc.mainProgram.id;
  plc.programs = plc.programs.map((p) => {
    if (p.id !== main) return p;
    const { [key]: _old, ...metadata } = p.program.metadata ?? {};
    if (text) metadata[key] = text;
    return { ...p, program: { ...p.program, metadata } };
  });
  void plc.persistWorkspace();
}
