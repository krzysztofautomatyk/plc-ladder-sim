/** What stands in the menu bar and in the Import/Export menu. One function for each menu. */
import { onTop } from "../../features/step7/desk/desk.svelte";
import { exportAi } from "../../features/export/exportAi.svelte";
import { plcopen } from "../../features/plcopen/plcopen.svelte";
import { ladder } from "../../features/ladder/lib/ladderEditing.svelte";
import { mirror } from "../../features/mirror/mirror.svelte";
import { openExample } from "../../features/sim7/example";
import type { S7Action } from "../../shared/types/s7";
import { s7 } from "../../features/sim7/s7.svelte";
import { addToWatch } from "../../features/sim7/valueMenu.svelte";
import { updates } from "../../features/updates/updates.svelte";
import type { IconName } from "../../shared/components/Icon.svelte";
import type { MenuItem, MenuSection } from "../../shared/components/menu";
import type { CommandId } from "../../shared/lib/keymap";
import { language, perLanguage, t, type Language } from "../../shared/i18n/index.svelte";
import { DELETE_KEY, QUIT_KEYS, withMod, withModShift } from "../../shared/lib/keys";
import type { AppView, ThemeMode, WatchDock } from "../../shared/types";
import { keymap } from "../../shared/stores/keymap.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { askDeleteProject, exportProjectCopy } from "../../features/projects/projectActions";
import { projectFiles } from "../../features/projects/projectFiles.svelte";
import { projectHistory, when } from "../projects/history";
import { command } from "./commands";
import { zoom } from "../../shared/stores/zoom.svelte";
import { saveDiagnostics } from "../../features/diagnostics/saveDiagnostics";
import { shell, type MenuId } from "./shell.svelte";

const RECENT = 6;

const open = (view: AppView, icon: IconName, label: string): MenuItem => ({ label, icon, run: () => plc.setView(view) });

/** A command with its shortcut, as the user has set it. */
function item(id: CommandId, title?: string): MenuItem {
  const { name, icon, disabled, why, run } = command(id);
  return { label: name, icon, disabled, run, title: disabled && why ? why : title, keys: keymap.hint(id) };
}

const newProject = () => item("new");
const newProgram = (): MenuItem => ({ label: t("New PLC Program"), icon: "plus", run: () => plc.addProgram() });
const processImage = () => open("memory", "cpu", t("Process Image"));
const allocation = () => open("alloc", "memory", t("Memory Allocation"));
const registerMap = () => item("map");
const diagnostics = (): MenuItem => ({ ...item("diagnostics"), label: t("Diagnostics") });
const openProject = (): MenuItem => ({ ...item("open"), label: t("Open Project (.plcproj)…") });
const saveAs = () => item("saveAs");
/** Files for somebody else: the open project and its own file stay as they are. */
const copies = (): MenuItem[] => [
  {
    label: t("Importuj projekt jako osobny…"),
    icon: "upload",
    title: t("Projekt z pliku .plcproj staje obok tych, które już są, i żadnego nie zastępuje"),
    disabled: !projectFiles.here,
    run: () => projectFiles.importCopy(),
  },
  {
    label: t("Eksportuj kopię projektu…"),
    icon: "download",
    title: t("Cały projekt w jednym pliku .plcproj, na przykład dla innej osoby; dalszy zapis trafia tam, gdzie dotąd"),
    disabled: !projectFiles.here || !shell.hasProject,
    run: () => exportProjectCopy(),
  },
];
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
  const past = projectHistory();
  const inside = new Set(past.map((p) => p.id));
  const here = past
    .filter((p) => p.id !== plc.activeProjectId)
    .map((p): MenuItem => ({ label: p.name, icon: "clock", keys: `${p.kind} · ${when(p.at)}`, title: projectFiles.pathOf(p.id) || t("Projekt zapisany w aplikacji"), run: () => plc.openProject(p.id) }));
  // A file whose project is not in the application, for example one from another computer.
  const files = projectFiles.projects.filter((f) => !inside.has(f.id)).map(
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
        item("save"),
        saveAs(),
      ],
    },
    { items: [{ ...item("github"), label: t("GitHub: wersje i wysyłanie…") }] },
    {
      title: t("Historia otwieranych"),
      items: [
        ...[...here, ...files].slice(0, RECENT),
        { label: t("Wszystkie projekty… ({0})", past.length), icon: "folder-open", title: t("Cała historia: otwórz, zmień nazwę, powiel albo usuń projekt"), run: () => (shell.projectsOpen = true) },
      ],
    },
    { items: [{ label: t("Close Project"), icon: "x", run: () => plc.closeProject() }] },
    { items: [...copies(), forAi()] },
    {
      title: t("Wymiana z CODESYS, OpenPLC i innymi"),
      items: [
        { label: t("Wczytaj PLCopen XML…"), icon: "upload", title: t("Programy LD z pliku stają się nowym projektem"), run: () => shell.plcopenInput?.click() },
        { label: t("Zapisz jako PLCopen XML"), icon: "download", title: t("Programy, zmienne i kolejność wywołań według IEC 61131-10"), disabled: !shell.hasProject, run: () => plcopen.write() },
      ],
    },
    { items: [item("settings")] },
    { items: [{ label: t("Quit"), icon: "x", keys: QUIT_KEYS, run: () => (shell.quitOpen = true) }] },
  ];
}

/** The same commands for the elements of a LAD or FBD network of an S7 block. */
function editStep7(): MenuSection[] {
  const desk = plc.view === "mirror" ? onTop.desk : null;
  const chosen = !!desk?.ids.size;
  const parts = desk?.sheet()?.graph().parts.filter((p) => desk.ids.has(p.id)) ?? [];
  const names = parts.flatMap((p) => [...Object.values(p.reads ?? {}), ...Object.values(p.writes ?? {}).flat()]).filter((n) => /^["#%]/.test(n));
  const watched = names.length ? [...new Set(names)] : mirror.selected ? [mirror.selected] : [];
  return [
    { items: [item("undo"), item("redo")] },
    { items: [item("apply"), item("applyAll"), item("network")] },
    {
      items: [
        { label: t("Cut"), icon: "x", keys: withMod("X"), disabled: !chosen, run: () => desk?.cutOut() },
        { label: t("Copy"), icon: "copy", keys: withMod("C"), disabled: !chosen, run: () => desk?.copy() },
        { label: t("Paste"), icon: "download", keys: withMod("V"), disabled: !desk?.canPaste || !desk.active, run: () => desk?.paste() },
        { label: t("Duplicate"), icon: "layers", keys: withMod("D"), disabled: !chosen, run: () => desk?.duplicate() },
        { label: t("Delete"), icon: "trash", keys: DELETE_KEY, disabled: !chosen, run: () => desk?.remove() },
        { label: t("Select All"), icon: "grid", keys: withMod("A"), disabled: !desk?.active, run: () => desk?.chooseAll() },
        { label: t("Add to Watch"), icon: "eye", disabled: !watched.length, run: async () => { for (const name of watched) await addToWatch(name); } },
      ],
    },
    {
      items: [
        { ...item("search"), label: t("Szukaj w całym projekcie…"), disabled: !mirror.index },
        onTop.find && !onTop.seek
          ? { label: t("Znajdź i zamień"), icon: "search", run: () => onTop.find?.() }
          : { label: t("Szukaj w sieciach…"), icon: "search", disabled: !onTop.seek, run: () => onTop.seek?.() },
      ],
    },
  ];
}

function edit(): MenuSection[] {
  if (plc.view === "mirror") return editStep7();
  const inEditor = plc.view === "ladder" && plc.activeProgram.kind !== "main";
  const chosen = inEditor && ladder.hasSelection;
  const canEdit = inEditor && !ladder.readOnly;
  const filled = inEditor && plc.program.rungs.length > 0;
  return [
    {
      items: [item("undo"), item("redo")],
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
        item("search", t("Szukaj użycia bitu, rejestru lub tagu w programie")),
        item("replace", t("Zamień adres w sieci, w programie albo w całym projekcie")),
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
    { title: t("Powiększenie: {0} %", zoom.percent), items: [item("larger"), item("smaller"), item("usual")] },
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

/** The simulated S7 has its own way to begin anew, and no process image of the simple ladder. */
function toolsS7(): MenuSection[] {
  const none = s7.on ? undefined : t("Najpierw uruchom symulację S7");
  const control = (label: string, icon: IconName, action: S7Action, title?: string): MenuItem => ({ label, icon, disabled: !s7.on, title: none ?? title, run: () => s7.control(action) });
  const fault = s7.on && s7.status?.state === "fault";
  return [
    { items: [item("start"), item("stop"), { ...control(t("1 cykl"), "chevron-right", "step", t("Wykonuje jeden cykl i czeka")), ...(fault ? { disabled: true, title: t("Sterownik zatrzymał się na błędzie. Użyj Restart w menu Narzędzia.") } : {}) }] },
    {
      items: [
        control(t("Restart"), "refresh", "cold", t("Wszystkie zmienne dostają wartości startowe")),
        control(t("Restart ciepły"), "refresh", "warm", t("Zmienne retentywne i wejścia zostają")),
        { label: t("Zwolnij wszystkie wymuszenia"), icon: "lock", disabled: !s7.status?.forces.length, title: s7.status?.forces.length ? undefined : t("Nic nie jest wymuszone"), run: () => s7.releaseAll() },
        { label: t("Zakończ symulację"), icon: "x", disabled: !s7.on, title: none, run: () => s7.unload() },
      ],
    },
    { items: [{ label: t("Wartości i zdarzenia"), icon: "activity", run: () => mirror.open({ key: "sim", label: t("Symulacja") }) }, { label: t("Scenariusze testów"), icon: "check", run: () => mirror.open({ key: "trials", label: t("Scenariusze testów") }) }, { label: t("Nagranie przebiegów"), icon: "activity", run: () => mirror.open({ key: "record", label: t("Nagranie przebiegów") }) }, { label: t("Raport problemów"), icon: "warning", run: () => mirror.open({ key: "report", label: t("Raport problemów") }) }] },
    { items: [diagnostics(), open("mcp", "bot", t("MCP AI"))] },
    { items: [item("settings"), item("shortcuts")] },
  ];
}

function tools(): MenuSection[] {
  if (shell.ofS7) return toolsS7();
  return [
    { items: [item("start"), item("stop")] },
    { items: [{ label: t("Reset I/O"), icon: "refresh", run: () => plc.resetMemory() }] },
    { items: [processImage(), allocation()] },
    { items: [diagnostics(), open("mcp", "bot", t("MCP AI"))] },
    { items: [item("settings"), item("shortcuts")] },
  ];
}

function comm(): MenuSection[] {
  return [
    {
      title: "Modbus TCP",
      items: [
        { label: plc.modbus.running ? t("Stop Modbus TCP") : t("Start Modbus TCP"), icon: "network", keys: keymap.hint("modbus"), run: () => shell.toggleModbus() },
        open("modbus", "settings", t("Modbus TCP Settings & Rules…")),
        registerMap(),
      ],
    },
    {
      title: "MCP AI",
      items: [
        { label: shell.mcpRunning ? t("Stop MCP AI Server") : t("Start MCP AI Server"), icon: "bot", keys: keymap.hint("mcp"), run: () => shell.toggleMcp() },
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
        { label: t("About PLC Ladder Simulator"), icon: "info", keys: keymap.hint("help"), run: () => (shell.aboutOpen = true) },
        { label: t("Zapisz diagnostykę…"), icon: "save", title: t("Dziennik, awarie i dane instalacji w jednym pliku ZIP; bez programów i bez nazwy użytkownika"), run: () => void saveDiagnostics() },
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
  return [{ items: [openProject(), saveAs()] }, { items: copies() }, { items: [forAi()] }, { title: t("Aktywny blok LAD: {0}", plc.program.name), items: blockFiles() }];
}
