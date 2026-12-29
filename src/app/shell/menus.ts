/** What stands in the menu bar and in the Import/Export menu. One function for each menu. */
import { exportAi } from "../../features/export/exportAi.svelte";
import { ladder } from "../../features/ladder/lib/ladderEditing.svelte";
import { openExample } from "../../features/sim7/example";
import { updates } from "../../features/updates/updates.svelte";
import type { IconName } from "../../shared/components/Icon.svelte";
import type { MenuItem, MenuSection } from "../../shared/components/menu";
import { language, perLanguage, t, type Language } from "../../shared/i18n/index.svelte";
import { DELETE_KEY, QUIT_KEYS, REDO_KEYS, withMod, withModShift } from "../../shared/lib/keys";
import type { AppView, ThemeMode, WatchDock } from "../../shared/types";
import { plc } from "../../shared/stores/plc.svelte";
import { askNewProject } from "../../features/projects/newProject.svelte";
import { askDeleteProject, saveProjectAsNow, saveProjectNow } from "../../features/projects/projectActions";
import { projectFiles } from "../../features/projects/projectFiles.svelte";
import { editorHistory } from "./history.svelte";
import { shell, type MenuId } from "./shell.svelte";

const RECENT = 8;

const open = (view: AppView, icon: IconName, label: string): MenuItem => ({ label, icon, run: () => plc.setView(view) });

const newProject = (): MenuItem => ({ label: t("New Project"), icon: "file-plus", keys: withMod("N"), run: askNewProject });
const newProgram = (): MenuItem => ({ label: t("New PLC Program"), icon: "plus", run: () => plc.addProgram() });
const processImage = () => open("memory", "cpu", t("Process Image"));
const allocation = () => open("alloc", "memory", t("Memory Allocation"));
const registerMap = () => open("regmap", "map", t("Modbus Register Map"));
const diagnostics = () => open("diagnostics", "activity", t("Diagnostics"));
const openProject = (): MenuItem => ({
  label: t("Open Project (.plcproj)…"),
  icon: "folder-open",
  keys: withMod("O"),
  run: () => shell.openProjectFile(),
});
const saveAs = (): MenuItem => ({
  label: t("Save Project As…"),
  icon: "download",
  keys: withModShift("S"),
  disabled: plc.busy || plc.applying,
  run: saveProjectAsNow,
});
const forAi = (): MenuItem => ({
  label: t("Eksport dla AI (Markdown)…"),
  icon: "download",
  title: t("Cały program jako tekst dla ChatGPT, Claude, Gemini i innych"),
  run: () => exportAi.show(),
});
/** The open LAD block as a file, apart from the project. */
const blockFiles = (): MenuItem[] => [
  {
    label: t("Wczytaj blok z pliku JSON…"),
    icon: "upload",
    title: t("Zastępuje sieci otwartego bloku siecią z pliku JSON"),
    run: () => shell.loadBlockFile(),
  },
  {
    label: t("Zapisz blok do JSON"),
    icon: "download",
    title: t("Tylko ten blok, bez reszty projektu"),
    run: () => plc.exportJson(),
  },
  { label: t("Zapisz bajtkod (hex)"), icon: "terminal", run: () => plc.exportBytecode() },
];

function file(): MenuSection[] {
  const recent = projectFiles.projects.slice(0, RECENT).map(
    (f): MenuItem => ({
      label: f.name,
      icon: "clock",
      keys: f.path.split(/[\\/]/).at(-2) ?? "",
      title: f.found ? f.path : t("Nie ma już pliku {0}", f.path),
      disabled: !f.found,
      run: () => projectFiles.open(f.path),
    }),
  );
  return [
    {
      items: [
        newProject(),
        openProject(),
        { label: t("Save Project"), icon: "save", keys: withMod("S"), disabled: plc.busy || plc.applying, run: saveProjectNow },
        saveAs(),
      ],
    },
    { title: t("Ostatnie projekty"), items: recent },
    { items: [{ label: t("Close Project"), icon: "x", run: () => plc.closeProject() }] },
    { items: [forAi()] },
    { title: t("Aktywny blok LAD: {0}", plc.program.name), items: blockFiles() },
    { items: [{ label: t("Quit"), icon: "x", keys: QUIT_KEYS, run: () => (shell.quitOpen = true) }] },
  ];
}

function edit(): MenuSection[] {
  const inEditor = plc.view === "ladder" && plc.activeProgram.kind !== "main";
  const chosen = inEditor && ladder.hasSelection;
  const canEdit = inEditor && !ladder.readOnly;
  const filled = inEditor && plc.program.rungs.length > 0;
  return [
    {
      items: [
        { label: t("Undo"), icon: "undo", keys: withMod("Z"), disabled: !editorHistory.canUndo, run: () => editorHistory.undo() },
        { label: t("Redo"), icon: "redo", keys: REDO_KEYS, disabled: !editorHistory.canRedo, run: () => editorHistory.redo() },
      ],
    },
    {
      items: [
        { label: t("Cut"), icon: "x", keys: withMod("X"), disabled: !(chosen && canEdit), run: () => ladder.cut() },
        { label: t("Copy"), icon: "copy", keys: withMod("C"), disabled: !chosen, run: () => ladder.copy() },
        { label: t("Paste"), icon: "download", keys: withMod("V"), disabled: !(inEditor && ladder.canPaste), run: () => ladder.paste() },
        { label: t("Duplicate"), icon: "layers", keys: withMod("D"), disabled: !(chosen && canEdit), run: () => ladder.duplicate() },
        { label: t("Copies on Next Addresses…"), icon: "layers", keys: withModShift("D"), disabled: !(filled && canEdit), run: () => ladder.openDialog("copies") },
        { label: t("Ready Networks…"), icon: "sparkles", keys: "G", disabled: !canEdit, run: () => ladder.openDialog("templates") },
        { label: t("Delete"), icon: "trash", keys: DELETE_KEY, disabled: !(chosen && canEdit), run: () => ladder.remove() },
        { label: t("Why Is It Off?"), icon: "help", keys: "?", disabled: !filled, run: () => ladder.askWhy() },
        { label: t("Add to Watch"), icon: "eye", keys: "A", disabled: !chosen, run: () => ladder.addToWatch() },
        { label: t("Select All"), icon: "grid", keys: withMod("A"), disabled: !inEditor, run: () => ladder.selectAll() },
      ],
    },
    {
      items: [
        {
          label: t("Search usage…"),
          icon: "search",
          keys: withMod("F"),
          title: t("Szukaj użycia bitu, rejestru lub tagu w programie"),
          disabled: !shell.hasProject,
          run: () => (shell.usageSearchOpen = true),
        },
        {
          label: t("Replace address…"),
          icon: "swap",
          keys: withModShift("F"),
          title: t("Zamień adres w sieci, w programie albo w całym projekcie"),
          disabled: !shell.hasProject || ladder.readOnly,
          run: () => ladder.openDialog("replace"),
        },
      ],
    },
    {
      items: [
        newProgram(),
        {
          label: t("Program Calls…"),
          icon: "layers",
          disabled: plc.activeProgram.kind !== "program",
          run: () => (shell.callsOf = plc.activeProgram.id),
        },
      ],
    },
  ];
}

const THEMES = perLanguage((): Array<[ThemeMode, string]> => [
  ["system", t("System Theme")],
  ["light", t("Light Theme")],
  ["dark", t("Dark Theme")],
]);
const DOCKS = perLanguage((): Array<[WatchDock, string, IconName]> => [
  ["docked", t("Dock right"), "dock"],
  ["floating", t("Undock (floating)"), "undock"],
  ["hidden", t("Hide"), "x"],
]);
const LANGUAGES: Array<[Language, string]> = [
  ["pl", "Polski"],
  ["en", "English"],
];

function view(): MenuSection[] {
  return [
    {
      title: t("Theme"),
      items: THEMES().map(([mode, label]) => ({
        label: t(label),
        icon: mode === "dark" ? "moon" : mode === "light" ? "sun" : "monitor",
        checked: plc.theme === mode,
        run: () => plc.setTheme(mode),
      })),
    },
    {
      title: t("Język"),
      items: LANGUAGES.map(([code, label]) => ({
        label,
        checked: language.current === code,
        run: () => language.set(code),
      })),
    },
    {
      title: t("Watch / Force panel"),
      items: [
        ...DOCKS().map(([dock, label, icon]) => ({
          label: t(label),
          icon,
          checked: plc.watchDock === dock,
          run: () => plc.setWatchDock(dock),
        })),
        open("watch", "eye", t("Full Watch / Force View")),
      ],
    },
    {
      items: [
        {
          label: t("Auto Save"),
          icon: "save",
          checked: plc.autoSaveEnabled,
          run: () => (plc.autoSaveEnabled = !plc.autoSaveEnabled),
        },
      ],
    },
  ];
}

function project(): MenuSection[] {
  const id = plc.activeProjectId;
  return [
    { items: [newProject(), newProgram(), { label: t("Add Watch / Force Table"), icon: "eye", run: () => plc.addWatchTable() }] },
    {
      items: [
        { label: t("Duplicate Project"), icon: "copy", disabled: !id, run: () => plc.duplicateProject(id!) },
        { label: t("Delete Project…"), icon: "trash", danger: true, disabled: !id, run: () => askDeleteProject(id!) },
      ],
    },
    { items: [open("tags", "tag", t("PLC Tags")), processImage(), allocation(), registerMap()] },
  ];
}

function tools(): MenuSection[] {
  return [
    { items: [{ label: t("Reset I/O"), icon: "refresh", run: () => plc.resetMemory() }] },
    { items: [processImage(), allocation()] },
    { items: [diagnostics(), open("mcp", "bot", t("MCP AI"))] },
  ];
}

function comm(): MenuSection[] {
  return [
    {
      title: "Modbus TCP",
      items: [
        { label: plc.modbus.running ? t("Stop Modbus TCP") : t("Start Modbus TCP"), icon: "cpu", run: () => shell.toggleModbus() },
        open("modbus", "settings", t("Modbus TCP Settings & Rules…")),
        registerMap(),
      ],
    },
    {
      title: "MCP AI",
      items: [
        { label: shell.mcpRunning ? t("Stop MCP AI Server") : t("Start MCP AI Server"), icon: "bot", run: () => shell.toggleMcp() },
        open("mcp", "settings", t("MCP AI Settings…")),
      ],
    },
  ];
}

const exerciseList = (): MenuItem => ({ label: t("Ćwiczenia…"), icon: "check", run: () => (shell.exercisesOpen = true) });
const packingLine = (): MenuItem => ({
  label: t("Przykład S7: linia pakowania"),
  icon: "play",
  title: t("Nowy projekt z gotowym programem S7-1500, instalacją i wizualizacją"),
  run: () => openExample(),
});

function help(): MenuSection[] {
  return [
    { items: [exerciseList(), packingLine()] },
    { items: [open("math", "sparkles", t("Math & Instruction Help")), diagnostics()] },
    {
      items: [
        { label: t("About PLC Ladder Simulator"), icon: "info", run: () => (shell.aboutOpen = true) },
        { label: t("Sprawdź aktualizacje…"), icon: "download", run: () => updates.show(true) },
      ],
    },
  ];
}

/** The menu bar from left to right. */
export const MENUS = perLanguage((): ReadonlyArray<{ id: MenuId; label: string; sections: () => MenuSection[] }> => [
  { id: "file", label: t("File"), sections: file },
  { id: "edit", label: t("Edit"), sections: edit },
  { id: "view", label: t("View"), sections: view },
  { id: "project", label: t("Project"), sections: project },
  { id: "tools", label: t("Tools"), sections: tools },
  { id: "comm", label: t("Communication"), sections: comm },
  { id: "help", label: t("Help"), sections: help },
]);

export function importExport(): MenuSection[] {
  return [{ items: [openProject(), saveAs()] }, { items: [forAi()] }, { items: blockFiles() }];
}
