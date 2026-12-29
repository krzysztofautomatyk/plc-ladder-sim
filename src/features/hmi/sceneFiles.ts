/** Setup and visualization as a file for a colleague who has the same program. */
import { api } from "../../shared/lib/api";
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
    plc.message = "Nie zapisano: opis w projekcie nie jest poprawnym plikiem JSON.";
    return;
  }
  const name = plc.projectName.replace(/[^\p{L}\d_. -]/gu, "_").trim() || "projekt";
  const res = await api.saveTextFile(`${name}.plcscene.json`, text);
  if (!res.ok) plc.message = `Nie zapisano: ${res.error}`;
}

/** What the simulator says against a scene; empty: nothing. The project keeps what it has. */
export async function unusable(texts: SceneTexts): Promise<string> {
  const res = await api.s7SceneCheck(texts.plant, texts.hmi);
  return res.ok ? "" : `symulator nie przyjmuje tego opisu (${(res.error ?? "").replace("BAD_SCENE: ", "")}).`;
}

export async function noteImport(file: string, texts: SceneTexts) {
  const res = await api.s7SceneImported(file, texts.plant, texts.hmi);
  if (!res.ok) plc.message = `Wczytano, ale bez wpisu w dzienniku: ${res.error}`;
}

export async function importScene(e: Event & { currentTarget: HTMLInputElement }) {
  const file = e.currentTarget.files?.[0];
  e.currentTarget.value = "";
  if (!file) return;
  const read = readSceneFile(await file.text(), parsePlan);
  if ("error" in read) {
    plc.message = `Nie wczytano „${file.name}”: ${read.error}`;
    return;
  }
  const own = read.plant ? parsePlan(read.plant) : null;
  // A set of somebody else writes nothing before the user has seen it.
  if (own && "plan" in own && own.plan.sets?.length) read.plant = JSON.stringify(asProposals(own.plan));
  const wrong = await unusable({ plant: read.plant ?? "", hmi: read.hmi ?? "" });
  if (wrong) {
    plc.message = `Nie wczytano „${file.name}”: ${wrong}`;
    return;
  }
  const project = plc.activeProjectId;
  const now = scene.texts;
  const lost = [read.plant && now.plant ? "Sygnały i opis instalacji" : "", read.hmi && now.hmi ? "Wizualizacja" : ""].filter(Boolean);
  if (lost.length) {
    const yes = await dialogs.confirm({ title: "Zastąpić to, co jest w projekcie?", text: `Plik „${file.name}” zastąpi w otwartym projekcie:`, items: lost, confirmLabel: "Zastąp" });
    if (!yes || plc.activeProjectId !== project) return;
  }
  await scene.set({ plant: read.plant ?? now.plant, hmi: read.hmi ?? now.hmi });
  plc.message = `Wczytano „${file.name}”.${lost.length ? " Cofnij przywraca poprzedni stan." : ""}`;
  await noteImport(file.name, { plant: read.plant ?? "", hmi: read.hmi ?? "" });
}
