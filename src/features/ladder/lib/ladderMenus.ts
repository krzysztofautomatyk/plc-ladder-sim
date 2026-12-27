/** Commands under the right mouse button, for an element and for a network. */
import type { MenuSection } from "../../../shared/components/ContextMenu.svelte";
import { DELETE_KEY, withAlt, withMod, withModShift } from "../../../shared/lib/keys";
import { plc } from "../../../shared/stores/plc.svelte";
import { fieldsOf, TYPE_NAMES, typeFamily } from "./elementFields";
import { ladder } from "./ladderEditing.svelte";
import { saveAsTemplate } from "./saveTemplate";

function clipboardItems(): MenuSection {
  return {
    items: [
      { label: "Wytnij", keys: withMod("X"), run: () => ladder.cut() },
      { label: "Kopiuj", keys: withMod("C"), run: () => ladder.copy() },
      { label: "Wklej", keys: withMod("V"), disabled: !ladder.canPaste, run: () => ladder.paste() },
      { label: "Powiel", keys: withMod("D"), run: () => ladder.duplicate() },
      { label: "Usuń", keys: DELETE_KEY, danger: true, run: () => ladder.remove() },
    ],
  };
}

/** What can be done while the program is only watched. */
function watchItems(id?: string): MenuSection {
  return {
    items: [
      { label: "Dlaczego nie działa?", keys: "?", run: () => ladder.askWhy(id) },
      { label: "Dodaj do Watch", keys: "A", run: () => ladder.addToWatch() },
      { label: "Pokaż na wykresie", run: () => ladder.showOnChart() },
    ],
  };
}

function reuseItems(): MenuSection {
  return {
    items: [
      { label: "Zamień adres…", keys: withModShift("F"), run: () => ladder.openDialog("replace") },
      { label: "Kopie z kolejnymi adresami…", keys: withModShift("D"), run: () => ladder.openDialog("copies") },
    ],
  };
}

export function elementMenu(id: string): MenuSection[] {
  const el = ladder.element(id);
  if (!el) return [];
  if (ladder.readOnly) return [watchItems(id)];
  const one = ladder.selection.length === 1;
  const family = typeFamily(el.type);
  const field = fieldsOf(el.type)[0];
  const siblings = ladder.siblings(id);
  return [
    {
      items: one
        ? [
            { label: "Właściwości…", keys: "Enter", run: () => ladder.openProperties(id) },
            ...(field
              ? [{ label: `Zmień: ${field.label}`, keys: "F2", run: () => ladder.startInline(id, field.key) }]
              : []),
          ]
        : [],
    },
    watchItems(id),
    clipboardItems(),
    reuseItems(),
    {
      items: [
        { label: "Dodaj gałąź równoległą", keys: "O", run: () => ladder.addBranch() },
        ...(siblings.branch.length > 1
          ? [{ label: "Zaznacz całą gałąź", run: () => ladder.selectMany(siblings.branch) }]
          : []),
        ...(siblings.group.length > 1
          ? [{ label: "Zaznacz całą grupę", run: () => ladder.selectMany(siblings.group) }]
          : []),
      ],
    },
    {
      title: "Zmień typ",
      items:
        one && family.length > 1
          ? family.map((type) => ({
              label: TYPE_NAMES[type],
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
        { label: "Wstaw sieć powyżej", run: () => ladder.addNetwork("above", rungId) },
        { label: "Wstaw sieć poniżej", keys: "N", run: () => ladder.addNetwork("below", rungId) },
        { label: "Wstaw gotową sieć…", keys: "G", run: () => ladder.openDialog("templates") },
      ],
    },
    clipboardItems(),
    {
      items: [
        ...reuseItems().items,
        { label: "Zapisz jako gotową sieć…", run: () => void saveAsTemplate() },
      ],
    },
    {
      items: [
        {
          label: "Przenieś w górę",
          keys: withAlt("↑"),
          disabled: at <= 0,
          run: () => ladder.moveNetworks("up"),
        },
        {
          label: "Przenieś w dół",
          keys: withAlt("↓"),
          disabled: at === rungs.length - 1,
          run: () => ladder.moveNetworks("down"),
        },
      ],
    },
    {
      items: [
        { label: collapsed ? "Rozwiń" : "Zwiń", run: () => ladder.toggleCollapsed(rungId) },
        { label: "Zwiń wszystkie", run: () => ladder.collapseAll(true) },
        { label: "Rozwiń wszystkie", run: () => ladder.collapseAll(false) },
      ],
    },
  ];
}
