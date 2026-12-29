/** What a right click on a project, program or watch table offers. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { MenuSection } from "../../shared/components/menu";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { askDeleteProject } from "../../features/projects/projectActions";

export type NavigatorEntry = "project" | "program" | "watch";

const PROMPTS = perLanguage(() => ({
  renameProject: { title: t("Zmiana nazwy projektu"), label: t("Nazwa projektu") },
  renameProgram: { title: t("Zmiana nazwy programu"), label: t("Nazwa programu") },
  renameWatch: { title: t("Zmiana nazwy tabeli"), label: t("Nazwa tabeli Watch / Force") },
}));

async function promptFor(kind: keyof ReturnType<typeof PROMPTS>, id = "") {
  const current = {
    renameProject: plc.projects.find((p) => p.id === id)?.name,
    renameProgram: plc.programs.find((p) => p.id === id)?.name,
    renameWatch: plc.watchTables.find((t) => t.id === id)?.name,
  }[kind];
  // Projects and programs need a name of their own; the store refuses a second one.
  const others = {
    renameProject: plc.projects.filter((p) => p.id !== id),
    renameProgram: plc.programs.filter((p) => p.id !== id),
    renameWatch: [],
  }[kind].map((p) => p.name.toLowerCase());
  const name = await dialogs.prompt({
    ...PROMPTS()[kind],
    value: current ?? "",
    maxlength: kind === "renameProgram" ? 60 : 80,
    check: (text) => (others.includes(text.toLowerCase()) ? t("Ta nazwa jest już zajęta.") : null),
  });
  if (!name) return;
  if (kind === "renameProject") plc.renameProject(id, name);
  else if (kind === "renameProgram") plc.renameProgram(id, name);
  else plc.renameWatchTable(id, name);
}

export function openWatch(id: string) {
  plc.openWatchTable(id);
  if (plc.view !== "ladder") plc.setView("ladder");
}

/** `openCalls` shows the calls of a program. */
export function navigatorMenu(
  kind: NavigatorEntry,
  id: string,
  openCalls: (id: string) => void,
): MenuSection[] {
  if (kind === "project") {
    const favorite = plc.favorites.includes(id);
    return [
      {
        items: [
          { label: t("Open project"), icon: "folder-open", run: () => plc.openProject(id) },
          {
            label: favorite ? t("Remove from favorites") : t("Add to favorites"),
            icon: favorite ? "star-filled" : "star",
            run: () => plc.toggleFavorite(id),
          },
          { label: t("Duplicate project"), icon: "copy", run: () => plc.duplicateProject(id) },
        ],
      },
      {
        items: [
          { label: t("Rename project…"), icon: "edit", run: () => promptFor("renameProject", id) },
          { label: t("Delete project"), icon: "trash", danger: true, run: () => askDeleteProject(id) },
        ],
      },
    ];
  }
  if (kind === "program") {
    const unit = plc.programs.find((p) => p.id === id);
    const fixed = !unit || unit.kind === "main";
    return [
      {
        items: [
          { label: t("Rename program…"), icon: "edit", disabled: fixed, run: () => promptFor("renameProgram", id) },
          { label: t("Program calls…"), icon: "layers", run: () => openCalls(id) },
        ],
      },
      {
        items: [
          { label: t("New PLC program"), icon: "plus", run: () => plc.addProgram() },
          { label: t("Delete program"), icon: "trash", danger: true, disabled: fixed, run: () => plc.removeProgram(id) },
        ],
      },
    ];
  }
  return [
    {
      items: [
        { label: t("Open in Watch / Force panel"), icon: "eye", run: () => openWatch(id) },
        { label: t("Rename table…"), icon: "edit", run: () => promptFor("renameWatch", id) },
        { label: t("Delete table"), icon: "trash", danger: true, run: () => plc.removeWatchTable(id) },
      ],
    },
  ];
}
