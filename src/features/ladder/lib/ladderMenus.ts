/** Commands under the right mouse button, for an element and for a network. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MenuSection } from "../../../shared/components/menu";
import { DELETE_KEY, withAlt, withMod, withModShift } from "../../../shared/lib/keys";
import { keymap } from "../../../shared/stores/keymap.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import { fieldsOf, TYPE_NAMES, typeFamily } from "../../../shared/ladder/elementFields";
import { ladder } from "./ladderEditing.svelte";
import { valueItems } from "./simulate";
import { saveAsTemplate } from "./saveTemplate";

function clipboardItems(): MenuSection {
  return {
    items: [
      { label: t("Wytnij"), keys: withMod("X"), run: () => ladder.cut() },
      { label: t("Kopiuj"), keys: withMod("C"), run: () => ladder.copy() },
      { label: t("Wklej"), keys: withMod("V"), disabled: !ladder.canPaste, run: () => ladder.paste() },
      { label: t("Powiel"), keys: withMod("D"), run: () => ladder.duplicate() },
      { label: t("Usuń"), keys: DELETE_KEY, danger: true, run: () => ladder.remove() },
    ],
  };
}

/** What can be done while the program is only watched. */
function watchItems(id?: string): MenuSection {
  return {
    items: [
      { label: t("Dlaczego nie działa?"), keys: "?", run: () => ladder.askWhy(id) },
      { label: t("Dodaj do Watch"), keys: "A", run: () => ladder.addToWatch() },
      { label: t("Pokaż na wykresie"), run: () => ladder.showOnChart() },
    ],
  };
}

function reuseItems(): MenuSection {
  return {
    items: [
      { label: t("Zamień adres…"), keys: keymap.hint("replace"), run: () => ladder.openDialog("replace") },
      { label: t("Kopie z kolejnymi adresami…"), keys: withModShift("D"), run: () => ladder.openDialog("copies") },
    ],
  };
}

/** `values` opens the window with all values of the element. */
export function elementMenu(id: string, values: () => void = () => {}): MenuSection[] {
  const el = ladder.element(id);
  if (!el) return [];
  if (ladder.readOnly) return [{ items: valueItems(el, values) }, watchItems(id)];
  const one = ladder.selection.length === 1;
  const family = typeFamily(el.type);
  const field = fieldsOf(el)[0];
  const siblings = ladder.siblings(id);
  return [
    {
      items: one
        ? [
            { label: t("Właściwości…"), keys: "Enter", run: () => ladder.openProperties(id) },
            ...(field
              ? [{ label: t("Zmień: {0}", field.label), keys: "F2", run: () => ladder.startInline(id, field.key) }]
              : []),
          ]
        : [],
    },
    watchItems(id),
    clipboardItems(),
    reuseItems(),
    {
      items: [
        { label: t("Dodaj gałąź równoległą"), keys: "O", run: () => ladder.addBranch() },
        ...(siblings.branch.length > 1
          ? [{ label: t("Zaznacz całą gałąź"), run: () => ladder.selectMany(siblings.branch) }]
          : []),
        ...(siblings.group.length > 1
          ? [{ label: t("Zaznacz całą grupę"), run: () => ladder.selectMany(siblings.group) }]
          : []),
      ],
    },
    {
      title: t("Zmień typ"),
      items:
        one && family.length > 1
          ? family.map((type) => ({
              label: TYPE_NAMES()[type],
              checked: type === el.type,
              run: () => ladder.setType(id, type),
            }))
          : [],
    },
  ];
}

export function networkMenu(rungId: string): MenuSection[] {
  const rungs = plc.program.rungs;
  const at = rungs.findIndex((r) => r.id === rungId);
  const collapsed = ladder.collapsed.has(rungId);
  if (ladder.readOnly) return [watchItems()];
  return [
    watchItems(),
    {
      items: [
        { label: t("Wstaw sieć powyżej"), run: () => ladder.addNetwork("above", rungId) },
        { label: t("Wstaw sieć poniżej"), keys: "N", run: () => ladder.addNetwork("below", rungId) },
        { label: t("Wstaw gotową sieć…"), keys: "G", run: () => ladder.openDialog("templates") },
      ],
    },
    clipboardItems(),
    {
      items: [
        ...reuseItems().items,
        { label: t("Zapisz jako gotową sieć…"), run: () => void saveAsTemplate() },
      ],
    },
    {
      items: [
        {
          label: t("Przenieś w górę"),
          keys: withAlt("↑"),
          disabled: at <= 0,
          run: () => ladder.moveNetworks("up"),
        },
        {
          label: t("Przenieś w dół"),
          keys: withAlt("↓"),
          disabled: at === rungs.length - 1,
          run: () => ladder.moveNetworks("down"),
        },
      ],
    },
    {
      items: [
        { label: collapsed ? t("Rozwiń") : t("Zwiń"), run: () => ladder.toggleCollapsed(rungId) },
        { label: t("Zwiń wszystkie"), run: () => ladder.collapseAll(true) },
        { label: t("Rozwiń wszystkie"), run: () => ladder.collapseAll(false) },
      ],
    },
  ];
}
