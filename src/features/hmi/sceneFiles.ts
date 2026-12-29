/** Setup and visualization as a file for a colleague who has the same program. */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { parsePlan } from "../sim7/plant";
import { asProposals } from "../sim7/sets";
import { scene, type SceneTexts } from "../sim7/scene.svelte";
import { readSceneFile, sceneFile } from "./hmi";

export async function exportScene() {
  let text: string;
  try {
    text = sceneFile(scene.texts);
  } catch {
    plc.problem = t("Nie zapisano: opis w projekcie nie jest poprawnym plikiem JSON.");
    return;
  }
  const name = plc.projectName.replace(/[^\p{L}\d_. -]/gu, "_").trim() || "projekt";
  const res = await api.saveTextFile(`${name}.plcscene.json`, text);
  if (!res.ok) plc.problem = t("Nie zapisano: {0}", res.error);
}

/** What the simulator says against a scene; empty: nothing. The project keeps what it has. */
export async function unusable(texts: SceneTexts): Promise<string> {
  const res = await api.s7SceneCheck(texts.plant, texts.hmi);
  return res.ok ? "" : t("symulator nie przyjmuje tego opisu ({0}).", (res.error ?? "").replace("BAD_SCENE: ", ""));
}

export async function noteImport(file: string, texts: SceneTexts) {
  const res = await api.s7SceneImported(file, texts.plant, texts.hmi);
  if (!res.ok) plc.problem = t("Wczytano, ale bez wpisu w dzienniku: {0}", res.error);
}

export async function importScene(e: Event & { currentTarget: HTMLInputElement }) {
  const file = e.currentTarget.files?.[0];
  e.currentTarget.value = "";
  if (!file) return;
  const read = readSceneFile(await file.text(), parsePlan);
  if ("error" in read) {
    plc.problem = t("Nie wczytano „{0}”: {1}", file.name, read.error);
    return;
  }
  const own = read.plant ? parsePlan(read.plant) : null;
  // A set of somebody else writes nothing before the user has seen it.
  if (own && "plan" in own && own.plan.sets?.length) read.plant = JSON.stringify(asProposals(own.plan));
  const wrong = await unusable({ plant: read.plant ?? "", hmi: read.hmi ?? "" });
  if (wrong) {
    plc.problem = t("Nie wczytano „{0}”: {1}", file.name, wrong);
    return;
  }
  const project = plc.activeProjectId;
  const now = scene.texts;
  const lost = [read.plant && now.plant ? t("Sygnały i opis instalacji") : "", read.hmi && now.hmi ? "Wizualizacja" : ""].filter(Boolean);
  if (lost.length) {
    const yes = await dialogs.confirm({ title: t("Zastąpić to, co jest w projekcie?"), text: t("Plik „{0}” zastąpi w otwartym projekcie:", file.name), items: lost, confirmLabel: t("Zastąp") });
    if (!yes || plc.activeProjectId !== project) return;
  }
  await scene.set({ plant: read.plant ?? now.plant, hmi: read.hmi ?? now.hmi });
  plc.message = t("Wczytano „{0}”.{1}", file.name, lost.length ? t(" Cofnij przywraca poprzedni stan.") : "");
  await noteImport(file.name, { plant: read.plant ?? "", hmi: read.hmi ?? "" });
}
