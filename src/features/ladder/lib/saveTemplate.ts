/** Saving chosen networks as a ready one, for this and every other project. */
import { dialogs } from "../../../shared/stores/dialogs.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import { newId } from "../elements/_shared/id";
import { ladder } from "./ladderEditing.svelte";
import { makeTemplate, READY_NETWORKS, type LadderTemplate } from "./templates";

/** The new template, or null when the person gave up or it could not be saved. */
export async function saveAsTemplate(): Promise<LadderTemplate | null> {
  const rungs = ladder.sourceNetworks();
  if (rungs.length === 0) {
    plc.message = "Najpierw zaznacz sieć do zapisania.";
    return null;
  }
  const labels = ladder.labelsOf(rungs);
  const name = await dialogs.prompt({
    title: "Zapisz jako gotową sieć",
    subtitle: rungs.length === 1 ? "Jedna sieć" : `Liczba sieci: ${rungs.length}`,
    label: "Nazwa",
    value: rungs[0]!.comment.trim().slice(0, 40),
    hint: "Będzie dostępna we wszystkich projektach.",
    maxlength: 40,
    check: (text) =>
      [...READY_NETWORKS, ...plc.templates].some((t) => t.name.toLowerCase() === text.toLowerCase())
        ? "Taka nazwa już jest."
        : null,
  });
  if (name === null) return null;
  const template = makeTemplate(newId("tpl"), name, rungs, labels, plc.symbols);
  const error = await plc.saveTemplates([...plc.templates, template]);
  plc.message = error ? `Nie zapisano gotowej sieci: ${error}` : `Zapisano gotową sieć: ${name}`;
  return error ? null : template;
}

export async function deleteTemplate(template: LadderTemplate): Promise<boolean> {
  const yes = await dialogs.confirm({
    title: "Usunąć gotową sieć?",
    text: `„${template.name}” zniknie z listy we wszystkich projektach. Sieci wstawione z niej wcześniej zostają.`,
    confirmLabel: "Usuń",
    danger: true,
  });
  if (!yes) return false;
  const error = await plc.saveTemplates(plc.templates.filter((t) => t.id !== template.id));
  plc.message = error ? `Nie usunięto: ${error}` : `Usunięto gotową sieć: ${template.name}`;
  return !error;
}
