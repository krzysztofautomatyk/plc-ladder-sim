/** What a right click on an entry of the imported project offers. */
import type { MenuItem, MenuSection } from "../../shared/components/menu";
import { t } from "../../shared/i18n/index.svelte";
import { copyToClipboard } from "../../shared/lib/copyToClipboard";
import type { MirrorItem } from "../../shared/types/mirror";
import { exportAi } from "../export/exportAi.svelte";
import { sessions } from "../step7/session/sessions.svelte";
import { mirror } from "./mirror.svelte";

/** A page of the tree that is no block: it can only be opened. */
export const pageMenu = (run: () => void): MenuSection[] => [{ items: [{ label: t("Otwórz"), icon: "folder-open", run }] }];

/** A folder; only the ones of blocks take a new block. */
export function folderMenu(open: boolean, toggle: () => void, create?: () => void): MenuSection[] {
  return [
    { items: create ? [{ label: t("Nowy blok…"), icon: "plus", run: create }] : [] },
    { items: [{ label: open ? t("Zwiń") : t("Rozwiń"), icon: "chevron-down", run: toggle }] },
  ];
}

export function itemMenu(item: MirrorItem, create: () => void): MenuSection[] {
  const block = item.kind === "block" || item.kind === "system";
  const own = item.kind === "block" || item.kind === "type";
  const draft = sessions.of(item);
  const send: MenuItem[] = [
    {
      label: t("Wyślij do TIA…"),
      icon: "upload",
      disabled: item.kind !== "block" || !(item.edited || draft?.dirty),
      title: t("Zapisuje ten blok w projekcie otwartym w TIA Portal; najpierw plan zmian"),
      run: () => void import("../tia/blocks.svelte").then(({ blocks }) => blocks.open(item.name)),
    },
    { label: t("Dla AI…"), icon: "download", title: t("Ten blok z tym, czego używa, jako tekst dla ChatGPT, Claude, Gemini i innych"), run: () => exportAi.show(item.id) },
  ];
  return [
    {
      items: [
        { label: t("Otwórz"), icon: "folder-open", run: () => mirror.openItem(item) },
        ...(block ? [{ label: t("Pokaż użycia {0}", item.name), icon: "search" as const, run: () => mirror.goTo(item.name) }] : []),
        { label: t("Kopiuj nazwę"), icon: "copy", run: () => void copyToClipboard(item.name) },
      ],
    },
    {
      items: own
        ? [
            { label: t("Zastosuj"), icon: "check", disabled: !draft?.dirty || sessions.busy, run: () => sessions.apply(draft) },
            { label: t("Nowy blok…"), icon: "plus", run: create },
          ]
        : [],
    },
    { items: own ? send : [] },
    {
      items: own
        ? [{ label: t("Cofnij do TIA"), icon: "undo", danger: true, disabled: !item.edited, title: t("Zmiany zrobione w aplikacji przepadną; blok zrobiony w aplikacji zniknie"), run: () => sessions.revert(item) }]
        : [],
    },
  ];
}
