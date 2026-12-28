/** Reads again what has changed in the project that was imported. */
import { plc } from "../../shared/stores/plc.svelte";
import { tia } from "../../shared/stores/tia.svelte";
import { mirror } from "../mirror/mirror.svelte";

const plain = (path: string) => path.replaceAll("/", "\\").toLowerCase();

/** Where the import came from: the TIA Portal that has it open, else its file. */
export function originOf(path: string) {
  const session = (tia.status?.sessions ?? []).find((s) => s.project && plain(s.project) === plain(path));
  return session ? { processId: session.processId, version: session.version, path: "" } : { processId: 0, version: 0, path };
}

export async function refreshImport(hardware: boolean, panels: boolean) {
  const { index, id } = mirror;
  if (!index?.path || tia.busy) return;
  plc.setView("tia");
  tia.open("whole");
  await tia.refresh();
  const scope = { compile: true, hardware, drives: false, panels, before: id };
  const found = await tia.readWhole(originOf(index.path), scope);
  // Another project can have been opened meanwhile.
  if (found && mirror.id === id) mirror.take(found.id, found.mirror, found.changes);
}
