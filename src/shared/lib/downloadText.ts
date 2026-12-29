/**
 * Saves text as a file. The app writes it into the Downloads folder and says
 * where; a download of the webview would end there without a word.
 */
import { t } from "../i18n/index.svelte";
import { isTauri } from "@tauri-apps/api/core";
import { savedFile } from "../stores/savedFile.svelte";
import { api } from "../ipc/api";

/** `true` once the file is there. */
export async function downloadText(filename: string, content: string): Promise<boolean> {
  if (!isTauri()) {
    downloadInBrowser(filename, content);
    return true;
  }
  const res = await api.saveTextFile(filename, content);
  if (res.ok && res.data) {
    savedFile.show(res.data);
    return true;
  }
  savedFile.fail(filename, res.error ?? t("save_text_file failed"));
  return false;
}

function downloadInBrowser(filename: string, content: string) {
  const url = URL.createObjectURL(new Blob([content], { type: "text/plain" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  // Not at once: the browser may not have begun to read it.
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
