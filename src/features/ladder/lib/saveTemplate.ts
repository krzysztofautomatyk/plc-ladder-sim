/** Saving chosen networks as a ready one, for this and every other project. */
import { t } from "../../../shared/i18n/index.svelte";
import { dialogs } from "../../../shared/stores/dialogs.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import { newId } from "../../../shared/ladder/elements/_shared/id";
import { ladder } from "./ladderEditing.svelte";
import {
  makeTemplate,
  READY_NETWORKS,
  type LadderTemplate,
} from "../../../shared/ladder/templates";

/** The new template, or null when the person gave up or it could not be saved. */
export async function saveAsTemplate(): Promise<LadderTemplate | null> {
  const rungs = ladder.sourceNetworks();
  if (rungs.length === 0) {
    plc.problem = t("Najpierw zaznacz sieć do zapisania.");
    return null;
  }
  const labels = ladder.labelsOf(rungs);
  const name = await dialogs.prompt({
    title: t("Zapisz jako gotową sieć"),
    subtitle: rungs.length === 1 ? t("Jedna sieć") : t("Liczba sieci: {0}", rungs.length),
    label: t("Nazwa"),
    value: rungs[0]!.comment.trim().slice(0, 40),
    hint: t("Będzie dostępna we wszystkich projektach."),
    maxlength: 40,
    check: (text) =>
      [...READY_NETWORKS, ...plc.templates].some((t) => t.name.toLowerCase() === text.toLowerCase())
        ? t("Taka nazwa już jest.")
        : null,
  });
  if (name === null) return null;
  const template = makeTemplate(newId("tpl"), name, rungs, labels, plc.symbols);
  const error = await plc.saveTemplates([...plc.templates, template]);
  plc.tell(error ? t("Nie zapisano gotowej sieci: {0}", error) : t("Zapisano gotową sieć: {0}", name), !!error);
  return error ? null : template;
}

export async function deleteTemplate(template: LadderTemplate): Promise<boolean> {
  const yes = await dialogs.confirm({
    title: t("Usunąć gotową sieć?"),
    text: t("„{0}” zniknie z listy we wszystkich projektach. Sieci wstawione z niej wcześniej zostają.", template.name),
    confirmLabel: t("Usuń"),
    danger: true,
  });
  if (!yes) return false;
  const error = await plc.saveTemplates(plc.templates.filter((t) => t.id !== template.id));
  plc.tell(error ? t("Nie usunięto: {0}", error) : t("Usunięto gotową sieć: {0}", template.name), !!error);
  return !error;
}
