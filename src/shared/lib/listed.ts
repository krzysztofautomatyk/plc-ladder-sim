import { t } from "../i18n/index.svelte";

/** The first of many names, and how many there are besides. */
export function listed(names: string[], most = 5): string {
  const shown = names.slice(0, most).join(", ");
  return names.length > most ? t("{0} i {1} innych", shown, names.length - most) : shown;
}
