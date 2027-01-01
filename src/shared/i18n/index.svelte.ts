/**
 * Two languages of the window: Polish and English.
 *
 * The text in the code is the key. `t("Zapisz")` shows "Zapisz" in Polish and what `dictionary/` says in English;
 * `t("New Project")` works the other way round. Without a window (tests, server rendering) the text of the code
 * is shown as it is, so tests do not depend on the language of the computer.
 */
import { toEnglish, toPolish } from "./dictionary";

export type Language = "pl" | "en";

const STORE = "plc-sim-language";

const chosenLanguage = (): Language | "system" => {
  const saved = typeof localStorage === "undefined" ? null : localStorage.getItem(STORE);
  return saved === "pl" || saved === "en" ? saved : "system";
};

/** The language that was chosen, else the one of the system. `null` keeps the texts of the code. */
function firstLanguage(): Language | null {
  if (typeof window === "undefined" || typeof localStorage === "undefined") return null;
  const saved = localStorage.getItem(STORE);
  if (saved === "pl" || saved === "en") return saved;
  if (saved === "source") return null;
  return navigator.language?.toLowerCase().startsWith("pl") ? "pl" : "en";
}

class Languages {
  current = $state<Language | null>(firstLanguage());

  /** What the user has chosen; `system` follows the computer. */
  chosen = $state<Language | "system">(chosenLanguage());

  set(language: Language | "system") {
    this.chosen = language;
    try {
      if (language === "system") localStorage.removeItem(STORE);
      else localStorage.setItem(STORE, language);
    } catch {
      // The choice then holds until the window closes.
    }
    this.current = language === "system" ? firstLanguage() : language;
  }
}

export const language = new Languages();

/** `text` in the language of the window; `{0}`, `{1}`… stand for `values`. */
export function t(text: string, ...values: Array<string | number | null | undefined>): string {
  const book = language.current === "en" ? toEnglish : language.current === "pl" ? toPolish : undefined;
  const shown = (book && Object.hasOwn(book, text) ? book[text] : undefined) ?? text;
  return values.length ? shown.replace(/\{(\d+)\}/g, (hole, i) => (Number(i) < values.length ? String(values[Number(i)]) : hole)) : shown;
}

/**
 * A table with texts at the top of a module. The module runs once, so the table is made again when the
 * language changes: `const NAMES = perLanguage(() => ({ plc: t("Sterownik") }))`, read as `NAMES().plc`.
 */
export function perLanguage<T>(make: () => T): () => T {
  let made: { of: Language | null; value: T } | undefined;
  return () => {
    if (made?.of !== language.current) made = { of: language.current, value: make() };
    return made!.value;
  };
}

/** For dates and numbers. */
export function localeTag(): string {
  return language.current === "en" ? "en-GB" : "pl-PL";
}
