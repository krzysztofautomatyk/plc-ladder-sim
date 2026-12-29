/**
 * The packing line that the application brings along: a program for an S7, its plant and its visualization.
 * It is made in `src-tauri/src/s7/example.rs` and tested there.
 */
import { language, t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { s7 } from "./s7.svelte";
import { errorText } from "./words";

export const exampleName = () => t("Linia pakowania");

/** Opens the example in a new project, with its program in the simulated CPU. */
export async function openExample(name = exampleName()): Promise<boolean> {
  const spoken = language.current === "en" ? "en" : "pl";
  const res = await api.s7Example(spoken);
  if (!res.ok || !res.data) {
    plc.tell(res.ok ? t("Ten przykład działa tylko w aplikacji na komputerze.") : errorText(res.error), true);
    return false;
  }
  const { archived, texts } = res.data;
  const before = plc.activeProjectId;
  await plc.newProject(name, "siemens");
  // A project that could not be made has left its reason in the message.
  if (plc.activeProjectId === before || plc.activeProjectId === null) return false;
  mirror.take(archived.id, archived.mirror);
  mirror.fresh = false;
  mirror.speak(spoken === "en" ? "en-US" : "pl-PL");
  plc.setScene(plc.activeProjectId, texts.plant, texts.hmi);
  mirror.open({ key: "visual", label: t("Wizualizacja") });
  await s7.load();
  plc.message = t("Przykład jest gotowy. Kliknij Uruchom, a potem Rozruch linii.");
  return true;
}
