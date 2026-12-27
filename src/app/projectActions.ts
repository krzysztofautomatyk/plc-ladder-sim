/**
 * Project-level actions for the File menu and the Save button.
 * Drafts of the tags, Modbus map and allocation views are committed first so
 * that "Save" saves everything visible in the project.
 */
import { plc } from "../shared/stores/plc.svelte";
import { symbolDraft } from "../features/symbols/symbolDraft.svelte";
import { modbusDraft, normalizeEntry } from "../features/modbus/modbusDraft.svelte";
import { allocationDraft } from "../features/memory/allocationDraft.svelte";

async function commitDrafts(): Promise<boolean> {
  if (symbolDraft.isDirty()) {
    const error = await symbolDraft.save();
    if (error) {
      plc.message = `Project not saved — PLC tags: ${error}`;
      return false;
    }
  }
  if (modbusDraft.isMapDirty(plc.modbusMap)) {
    const error = await plc.saveModbusMap({
      entries: modbusDraft.entries.map((e) => normalizeEntry(e)),
      identity_fallback: modbusDraft.identity,
      write_protect_mode: modbusDraft.writeMode,
    });
    if (error) {
      plc.message = `Project not saved — Modbus map: ${error}`;
      return false;
    }
    modbusDraft.loadMap(plc.modbusMap);
  }
  if (allocationDraft.isDirty()) {
    const values = allocationDraft.values;
    const invalid = Object.values(values).some(
      (v) => v === null || !Number.isFinite(v) || v < 0,
    );
    if (invalid) {
      plc.message = "Project not saved — memory allocation has an empty or invalid field";
      return false;
    }
    const error = await allocationDraft.save();
    if (error) {
      plc.message = `Project not saved — memory allocation: ${error}`;
      return false;
    }
  }
  return true;
}

export async function saveProjectNow(): Promise<boolean> {
  if (!(await commitDrafts())) return false;
  return (await plc.saveProject()) === null;
}

export async function exportProjectNow(): Promise<void> {
  if (!(await commitDrafts())) return;
  await plc.exportProjectJson();
}
