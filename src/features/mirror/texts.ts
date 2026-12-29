import { localeTag, perLanguage } from "../../shared/i18n/index.svelte";

/** Texts of an import in several languages: `\u0001en-GB\u0002text\u0001sv-SE\u0002text`. */
export function inLanguage(text: string | undefined, language: string): string {
  if (!text) return "";
  if (!text.startsWith("\u0001")) return text;
  const all = text
    .split("\u0001")
    .filter(Boolean)
    .map((part) => part.split("\u0002") as [string, string]);
  return (all.find(([l]) => l === language) ?? all[0])?.[1] ?? "";
}

const NAMES = perLanguage(() => (typeof Intl === "undefined" ? undefined : new Intl.DisplayNames([localeTag()], { type: "language" })));

/** `angielski (Wielka Brytania)` for `en-GB`. */
export function languageName(code: string): string {
  try {
    return NAMES()?.of(code) ?? code;
  } catch {
    return code;
  }
}
