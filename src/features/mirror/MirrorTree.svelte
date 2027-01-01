<script lang="ts">
  /** The imported project of TIA Portal in the project tree: devices, networks and programs. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon, { type IconName } from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { KINDS, titleOf } from "./hardware/hardware";
  import { kindOf, labelOf, mirror, reasonOf } from "./mirror.svelte";
  import { TABLES } from "./data/tables";
  import type { AppView } from "../../shared/types";
  import type { MirrorItem } from "../../shared/types/mirror";

  import { drag, type Load } from "../step7/desk/drag.svelte";
  import { sessions } from "../step7/session/sessions.svelte";
  import NewBlockDialog from "../step7/NewBlockDialog.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import type { MenuRequest, MenuSection } from "../../shared/components/menu";
  import { folderMenu, itemMenu, pageMenu } from "./treeMenu";
  let making = $state.raw<{ cpu: number; group: string; type?: boolean } | null>(null);
  /** Pages of the application that belong to the tools of the project. */
  interface More {
    view: AppView;
    label: string;
    icon: IconName;
    title: string;
    meta?: string;
  }
  let { search = "", more = [] }: { search?: string; more?: More[] } = $props();
  let open = $state<Record<string, boolean>>({ plc: true, "plc/blocks": true, sim: true, tools: true });

  const wanted = $derived(search.trim().toLowerCase());
  const isOpen = (key: string) => !!wanted || !!open[key];
  const toggle = (key: string) => (open = { ...open, [key]: !open[key] });
  const ORDER = ["OB", "FB", "FC", "GlobalDB", "InstanceDB", "ArrayDB"];

  interface Folder {
    name: string;
    path: string;
    folders: Folder[];
    items: MirrorItem[];
    count: number;
  }

  /** Folders of TIA Portal come before the blocks in them. */
  function tree(items: MirrorItem[]): Folder {
    const root: Folder = { name: "", path: "", folders: [], items: [], count: 0 };
    for (const item of items) {
      if (wanted && !labelOf(item).toLowerCase().includes(wanted)) continue;
      let at = root;
      at.count += 1;
      for (const name of item.group.split("/").filter(Boolean)) {
        let next = at.folders.find((f) => f.name === name);
        if (!next) at.folders.push((next = { name, path: `${at.path}/${name}`, folders: [], items: [], count: 0 }));
        at = next;
        at.count += 1;
      }
      at.items.push(item);
    }
    const sort = (f: Folder) => {
      f.folders.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
      f.items.sort((a, b) => ORDER.indexOf(a.class ?? "") - ORDER.indexOf(b.class ?? "") || a.number - b.number || a.name.localeCompare(b.name));
      f.folders.forEach(sort);
    };
    sort(root);
    return root;
  }

  const PARTS: { key: string; kind: MirrorItem["kind"]; label: string; icon: IconName }[] = $derived([
    { key: "blocks", kind: "block", label: t("Program blocks"), icon: "folder" },
    { key: "system", kind: "system", label: t("System blocks"), icon: "cpu" },
    { key: "tags", kind: "tags", label: t("PLC tags"), icon: "tag" },
    { key: "types", kind: "type", label: t("PLC data types"), icon: "grid" },
    { key: "watch", kind: "watch", label: t("Watch tables"), icon: "eye" },
  ]);
  const cpus = $derived(
    (mirror.index?.cpus ?? []).map((cpu) => ({
      cpu,
      parts: PARTS.map((p) => ({ ...p, tree: tree(cpu.items.filter((i) => i.kind === p.kind)) })).filter((p) => p.tree.count),
    })),
  );
  const PANEL_PARTS: { kinds: MirrorItem["kind"][]; label: string; icon: IconName }[] = $derived([
    { kinds: ["screen", "popup", "template"], label: t("Screens"), icon: "monitor" },
    { kinds: ["hmitags"], label: t("HMI tags"), icon: "tag" },
    { kinds: ["alarms"], label: t("HMI alarms"), icon: "warning" },
    { kinds: ["textlist"], label: t("Text lists"), icon: "file" },
    { kinds: ["connection"], label: t("Connections"), icon: "swap" },
  ]);
  const panels = $derived(
    (mirror.index?.panels ?? []).map((panel, i) => ({
      key: `hmi${i}`,
      label: panel.device && panel.device !== panel.name ? `${panel.device} – ${panel.name}` : panel.name,
      parts: PANEL_PARTS.map((p) => ({ ...p, tree: tree(panel.items.filter((item) => p.kinds.includes(item.kind))) })).filter((p) => p.tree.count),
    })),
  );
  const UNGROUPED = $derived(t("Ungrouped devices"));
  const groups = $derived.by(() => {
    const all = new Map<string, typeof mirror.devices>();
    for (const d of mirror.devices) {
      if (wanted && !`${d.name} ${d.model} ${d.nodes.map((n) => n.address).join(" ")}`.toLowerCase().includes(wanted)) continue;
      const group = d.device.group === "\u0001" ? UNGROUPED : d.device.group;
      all.set(group, [...(all.get(group) ?? []), d]);
    }
    for (const list of all.values()) list.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
    return [...all];
  });
  const ICONS: Record<string, IconName> = { OB: "file", FB: "layers", FC: "layers", DB: "table", UDT: "grid" };
  const icon = (item: MirrorItem): IconName =>
    item.error || item.protected ? "lock" : (ICONS[kindOf(item)] ?? (item.kind === "watch" ? "eye" : (PANEL_PARTS.find((p) => p.kinds.includes(item.kind))?.icon ?? "table")));
  /** A block goes into a network as a call, a data block as an operand. */
  function loadOf(item: MirrorItem): Load | null {
    if (item.kind !== "block" && item.kind !== "system") return null;
    if (item.class === "FB" || item.class === "FC") return { kind: "block", id: item.id };
    return item.class?.endsWith("DB") ? { kind: "operand", text: `"${item.name}"` } : null;
  }
  function press(e: PointerEvent, item: MirrorItem) {
    const load = loadOf(item);
    if (!load) return;
    if (load.kind === "block") void mirror.load(item.id);
    drag.press(e, load, item.name);
  }
  let menu = $state.raw<MenuRequest | null>(null);
  /** A new block goes into the folder that was clicked: `plc1/blocks/Line/Drives`. */
  function createIn(key: string) {
    const [plcKey = "", part = "", ...folders] = key.split("/");
    making = { cpu: Number(plcKey.slice(3)) || 0, group: folders.join("/"), type: part === "types" };
  }
  const createAt = (item: MirrorItem) => (making = { cpu: mirror.cpuOf(item.id), group: ["block", "type"].includes(item.kind) ? item.group : "", type: item.kind === "type" });
  function showMenu(e: MouseEvent, label: string, sections: MenuSection[]) {
    e.preventDefault();
    e.stopPropagation();
    // From the keyboard there is no pointer: the menu opens at the entry.
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: e.clientX || box.left + 24, y: e.clientY || box.bottom, label, sections };
  }
  /** Folders of blocks and of data types, where a new one can be made. */
  const takesNew = (key: string) => /^plc\d*(\/(blocks|types)(\/|$)|$)/.test(key);
  const active = (key: string) => (key.startsWith("view:") ? plc.view === key.slice(5) : plc.view === "mirror" && mirror.active === key);
</script>

{#snippet row(key: string, label: string, depth: number, ico: IconName, meta: string)}
  <button type="button" class="nav-item" aria-expanded={isOpen(key)} onclick={() => toggle(key)} oncontextmenu={(e) => showMenu(e, label, folderMenu(isOpen(key), () => toggle(key), takesNew(key) ? () => createIn(key) : undefined))}>
    <span class="indent" style:width="{depth * 14}px"></span>
    <span class="chev" class:shut={!isOpen(key)}><Icon name="chevron-down" size={12} /></span>
    <span class="nav-ico"><Icon name={ico === "folder" && isOpen(key) ? "folder-open" : ico} size={16} /></span>
    <span class="nav-label">{label}</span>
    <span class="nav-meta">{meta}</span>
  </button>
{/snippet}

{#snippet leaf(key: string, label: string, depth: number, ico: IconName, meta: string, kind: string, title: string, run: () => void, item?: MirrorItem)}
  <button type="button" class="nav-item leaf" class:active={active(key)} {title} onpointerdown={(e) => item && press(e, item)} onclick={() => !drag.justNow && run()} oncontextmenu={(e) => showMenu(e, label, item ? itemMenu(item, () => createAt(item)) : pageMenu(run))}>
    <span class="indent" style:width="{depth * 14 + 12}px"></span>
    <span class="nav-ico {kind}"><Icon name={ico} size={16} /></span>
    <span class="nav-label">{label}</span>
    {#if item && sessions.isDirty(item.id)}<span class="dirty" role="img" title={t("Niezapisane zmiany")} aria-label={t("Niezapisane zmiany")}>●</span>{/if}
    <span class="nav-meta">{meta}</span>
  </button>
{/snippet}

{#snippet inside(folder: Folder, base: string, depth: number)}
  {#each folder.folders as f (f.path)}
    {@render row(`${base}${f.path}`, f.name, depth, "folder", String(f.count))}
    {#if isOpen(`${base}${f.path}`)}{@render inside(f, base, depth + 1)}{/if}
  {/each}
  {#each folder.items as item (item.id)}
    {@const kind = kindOf(item)}
    {@render leaf(
      `item:${item.id}`,
      item.name,
      depth,
      icon(item),
      item.kind === "block" || item.kind === "system" ? `${kind}${item.number}` : "",
      `kind-${kind}`,
      item.error ? `${labelOf(item)}: ${reasonOf(item)}` : labelOf(item),
      () => mirror.openItem(item),
      item,
    )}
  {/each}
{/snippet}

{#if menu}{#key menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/key}{/if}
{#if making}<NewBlockDialog place={making} onClose={() => (making = null)} />{/if}
<div class="nav-group tree">
  {#if mirror.loading}<p class="nav-empty">{t("Wczytywanie importu z TIA Portal…")}</p>{/if}
  {#if mirror.error && !mirror.index}<p class="nav-empty">{mirror.error}</p>{/if}
  {#if mirror.index}
    {#each cpus as { cpu, parts }, i (cpu.name)}
      {@const key = i ? `plc${i}` : "plc"}
      {@render row(key, `${cpu.name} [${cpu.type}]`, 0, "cpu", "")}
      {#if isOpen(key)}
        {#if !i}{@render leaf("calls", t("Call structure"), 1, "layers", "", "", t("Hierarchia wywołań od OB w dół"), () => mirror.open({ key: "calls", label: t("Call structure") }))}{/if}
        {@render leaf("newblock", t("Nowy blok…"), 1, "plus", "", "", t("FB, FC, OB, DB albo typ danych"), () => createIn(key))}
        {#each parts as p (p.key)}
          {@render row(`${key}/${p.key}`, p.label, 1, p.icon, String(p.tree.count))}
          {#if isOpen(`${key}/${p.key}`)}{@render inside(p.tree, `${key}/${p.key}`, 2)}{/if}
        {/each}
      {/if}
    {/each}
    {#each panels as p (p.key)}
      {#if !wanted || p.parts.length}
        {@render row(p.key, p.label, 0, "monitor", "HMI")}
        {#if isOpen(p.key)}
          {#each p.parts as part (part.label)}
            {@render row(`${p.key}/${part.label}`, part.label, 1, part.icon, String(part.tree.count))}
            {#if isOpen(`${p.key}/${part.label}`)}{@render inside(part.tree, `${p.key}/${part.label}`, 2)}{/if}
          {/each}
        {/if}
      {/if}
    {/each}
    {@render row("sim", t("Symulacja"), 0, "play", "")}
    {#if isOpen("sim")}
      {@render leaf("sim", t("Wartości i zdarzenia"), 1, "activity", "", "", t("Program wykonywany w aplikacji: wartości, zdarzenia, wymuszenia"), () => mirror.open({ key: "sim", label: t("Symulacja") }))}
      {@render leaf("signals", t("Sygnały"), 1, "zap", "", "", t("Co musi być włączone, żeby linia ruszyła, i czym się ją obsługuje"), () => mirror.open({ key: "signals", label: t("Sygnały") }))}
      {@render leaf("trials", t("Scenariusze testów"), 1, "check", "", "", t("Kroki, które sprawdzają program, z raportem"), () => mirror.open({ key: "trials", label: t("Scenariusze testów") }))}
      {@render leaf("record", t("Nagranie przebiegów"), 1, "activity", "", "", t("Wykres zmiennych cykl po cyklu, z wyzwalaczem"), () => mirror.open({ key: "record", label: t("Nagranie przebiegów") }))}
      {@render leaf("visual", t("Wizualizacja"), 1, "monitor", "", "", t("Obraz linii, który reaguje na program"), () => mirror.open({ key: "visual", label: t("Wizualizacja") }))}
      {@render leaf("plant", t("Instalacja"), 1, "activity", "", "", t("Napędy, czujniki i wózki wokół symulowanego sterownika"), () => mirror.open({ key: "plant", label: t("Instalacja") }))}
    {/if}
    {@render row("devices", t("Urządzenia i sieci"), 0, "wifi", String(mirror.devices.length || ""))}
    {#if isOpen("devices")}
      {@render leaf("net", t("Devices & networks"), 1, "wifi", "", "", t("Podsieci i urządzenia"), () => mirror.open({ key: "net", label: t("Devices & networks") }))}
      {@render leaf("topology", t("Topology"), 1, "swap", "", "", t("Kable między portami"), () => mirror.open({ key: "topology", label: t("Topology") }))}
      {@render leaf("gsd", t("GSD files"), 1, "file", "", "", t("Opisy urządzeń innych producentów"), () => mirror.open({ key: "gsd", label: t("GSD files") }))}
      {@render leaf("io", t("Lista I/O"), 1, "table", String(mirror.io.length || ""), "", t("Wejścia i wyjścia z modułami, także do Excela"), () => mirror.open({ key: "io", label: t("Lista I/O") }))}
      {#each groups as [group, list] (group)}
        {#if group}{@render row(`dev/${group}`, group, 1, "folder", String(list.length))}{/if}
        {#if !group || isOpen(`dev/${group}`)}
          {#each list as d (d.name)}
            {@render leaf(`dev:${d.name}`, titleOf(d), group ? 2 : 1, KINDS()[d.kind].icon, "", "", titleOf(d), () => mirror.openDevice(d.name))}
          {/each}
        {/if}
      {/each}
    {/if}
    {@render row("tools", t("Tools"), 0, "zap", "")}
    {#if isOpen("tools")}
      {@render leaf("report", t("Raport problemów"), 1, "warning", "", "", t("Podwójne zapisy, nieużywane bloki i tagi"), () => mirror.open({ key: "report", label: t("Raport problemów") }))}
      {@render leaf("tools", t("Narzędzia TIA"), 1, "zap", "", "", t("Odsyłacze, sumy, Safety, eksporty i porównanie ze sterownikiem"), () => mirror.open({ key: "tools", label: t("Narzędzia TIA") }))}
      {#each mirror.index.tables ?? [] as t (t.key)}
        {@const title = TABLES()[t.key]?.title ?? t.key}
        {@render leaf(`table:${t.key}`, title, 2, "table", String(t.count ?? ""), "", title, () => mirror.open({ key: `table:${t.key}`, label: title }))}
      {/each}
      {#each more as m (m.view)}
        {@render leaf(`view:${m.view}`, m.label, 1, m.icon, m.meta ?? "", "", m.title, () => plc.setView(m.view))}
      {/each}
    {/if}
  {/if}
</div>

<style>
  .tree {
    padding: 0;
    display: grid;
    gap: 1px;
  }
  .nav-item {
    padding-left: 6px;
    gap: 5px;
    text-align: left;
    contain: content;
  }
  .indent {
    flex-shrink: 0;
  }
  .dirty {
    color: var(--accent-text);
    font-size: 12px;
  }
  .chev {
    display: inline-flex;
    color: var(--text-muted);
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .leaf:not(.active) .kind-OB {
    color: var(--s7-ob);
  }
  .leaf:not(.active) .kind-FB {
    color: var(--s7-fb);
  }
  .leaf:not(.active) .kind-FC {
    color: var(--s7-fc);
  }
  .leaf:not(.active) .kind-DB {
    color: var(--s7-db);
  }
  .leaf:not(.active) .kind-UDT {
    color: var(--s7-udt);
  }
</style>
