/** The program as one Markdown file for an AI chat: ChatGPT, Claude, Gemini and others. */
import { api } from "../../shared/lib/api";
import { downloadText } from "../../shared/lib/downloadText";
import { plc } from "../../shared/stores/plc.svelte";
import { mirror } from "../mirror/mirror.svelte";

/** About so many characters are one token in code with Polish comments. */
const PER_TOKEN = 3;
/** More than this does not fit into most chats at once. */
const MUCH = 150_000;

export const tokensOf = (text: string) => Math.round(text.length / PER_TOKEN / 1000) * 1000 || 1000;

export function sizeText(tokens: number): string {
  const size = `około ${tokens.toLocaleString("pl-PL")} tokenów`;
  return tokens > MUCH ? `${size}. To dużo jak na jedną rozmowę: jeśli AI odmówi, wyeksportuj pojedynczy blok` : size;
}

class ExportAi {
  open = $state(false);
  /** The block that one came from; null offers only the whole program. */
  item = $state<number | null>(null);
  busy = $state(false);
  error = $state("");

  show(item: number | null = null) {
    this.item = item;
    this.error = "";
    this.open = true;
  }

  async save(onlyBlock: boolean, panels: boolean): Promise<boolean> {
    this.busy = true;
    this.error = "";
    const res = await api.exportForAi(plc.tiaProject(), plc.controller === "siemens", mirror.index ? mirror.id : null, {
      item: onlyBlock ? this.item : null,
      panels,
      language: mirror.language,
    });
    this.busy = false;
    if (!res.ok || !res.data) {
      this.error = res.error ?? "Nie udało się przygotować pliku.";
      return false;
    }
    const { name, text, blocks, missing } = res.data;
    if (!(await downloadText(name, text))) return false;
    const gaps = missing ? ` Bez kodu: ${missing} (chronione albo nieudostępnione przez TIA Portal).` : "";
    plc.message = `Eksport dla AI: bloki ${blocks}, ${sizeText(tokensOf(text))}.${gaps}`;
    this.open = false;
    return true;
  }
}

export const exportAi = new ExportAi();
