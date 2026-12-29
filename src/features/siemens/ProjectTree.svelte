<script lang="ts">
  /** Program blocks and PLC tags in the project tree, arranged as in TIA Portal. */
  import { t } from "../../shared/i18n/index.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import Icon from "../../shared/components/Icon.svelte";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import BlockDialog, { type BlockQuestion } from "./BlockDialog.svelte";
  import { DATA_BLOCK, DEFAULT_TABLE, isPlcTag, membersOf, nameError, type Block } from "../../shared/project/siemensBlocks";
  import { siemens } from "./siemens.svelte";

  let { search = "", onOpenProgramCalls }: { search?: string; onOpenProgramCalls?: (id: string) => void } = $props();

  let closed = $state<Record<string, boolean>>({ "sys:": true });
  let menu = $state.raw<MenuRequest | null>(null);
  let question = $state.raw<BlockQuestion | null>(null);
  let dragged = $state("");
  let over = $state<string | null>(null);

  const wanted = $derived(search.trim().toLowerCase());
  const shown = (b: Block) => !wanted || `${b.name} ${b.kind}${b.number}`.toLowerCase().includes(wanted);
  const ORDER = { OB: 0, FC: 1, DB: 2 };
  const own = $derived(
    siemens.blocks
      .filter((b) => !b.instance && shown(b))
      .sort((a, b) => ORDER[a.kind] - ORDER[b.kind] || a.number - b.number),
  );
  const system = $derived(siemens.blocks.filter((b) => b.instance && shown(b)).sort((a, b) => a.number - b.number));
  const errors = $derived(plc.programGraphErrors);
  const inTable = (table: string) => plc.symbols.filter((t) => isPlcTag(t) && (t.siemens?.table ?? "") === table).length;
  const isOpen = (key: string) => !!wanted || !closed[key];
  const toggle = (key: string) => (closed = { ...closed, [key]: !closed[key] });

  function isActive(b: Block) {
    return b.kind === "DB" ? plc.view === "db" && siemens.openDb === b.name : plc.view === "ladder" && plc.activeProgramId === b.key;
  }

  function open(b: Block) {
    if (b.kind === "DB") siemens.showDb(b.name);
    else plc.selectProgram(b.key);
  }

  async function askName(title: string, label: string, value: string, others: string[]): Promise<string | null> {
    return dialogs.prompt({
      title,
      label,
      value,
      maxlength: 60,
      check: (text) => nameError(text, others.filter((o) => o !== value)) || null,
    });
  }

  async function newGroup(parent: string) {
    const name = await askName(t("Nowa grupa"), parent ? t("Nazwa grupy w {0}", parent) : t("Nazwa grupy"), "", siemens.children(parent));
    if (!name) return;
    const error = siemens.addGroup(parent, name);
    if (error) plc.message = error;
    else if (parent) closed = { ...closed, [`g:${parent}`]: false };
  }

  async function renameGroup(path: string) {
    const parent = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
    const old = path.slice(parent ? parent.length + 1 : 0);
    const name = await askName(t("Zmiana nazwy grupy"), t("Nazwa grupy"), old, siemens.children(parent));
    if (name) plc.message = siemens.renameGroup(path, name) || t("Grupa: {0}", name);
  }

  async function removeBlock(b: Block) {
    const uses = b.kind === "DB" ? siemens.uses(membersOf(b.name, plc.symbols)) : [];
    const agreed = await dialogs.confirm({
      title: t("Usunąć {0} [{1}{2}]?", b.name, b.kind, b.number),
      text: uses.length
        ? t("Jego zmiennych używają: {0}{1}. W tych sieciach zostaną adresy bez nazwy.", uses.slice(0, 5).join("; "), uses.length > 5 ? t(" i inne") : "")
        : b.kind === "DB"
          ? t("Znikną wszystkie jego zmienne i wartości początkowe.")
          : t("Zniknie program tego bloku i jego wywołania."),
      confirmLabel: t("Usuń"),
      danger: true,
    });
    if (!agreed) return;
    if (b.kind === "DB") plc.message = (await siemens.removeDb(b.name)) || t("Usunięto {0}", b.name);
    else plc.removeProgram(b.key);
  }

  function show(e: MouseEvent, label: string, sections: MenuRequest["sections"]) {
    e.preventDefault();
    e.stopPropagation();
    menu = { x: e.clientX, y: e.clientY, label, sections };
  }

  const adding = (group: string) => ({
    items: [
      { label: t("Dodaj funkcję (FC)…"), run: () => (question = { what: "add", group, kind: "FC" }) },
      { label: t("Dodaj blok danych (DB)…"), run: () => (question = { what: "add", group, kind: "DB" }) },
      { label: t("Dodaj grupę…"), run: () => void newGroup(group) },
    ],
  });

  function groupMenu(e: MouseEvent, path: string) {
    show(e, path || t("Program blocks"), [
      adding(path),
      ...(path
        ? [
            {
              items: [
                { label: t("Zmień nazwę…"), run: () => void renameGroup(path) },
                { label: t("Usuń grupę (bloki zostają)"), danger: true, run: () => siemens.removeGroup(path) },
              ],
            },
          ]
        : []),
    ]);
  }

  function blockMenu(e: MouseEvent, b: Block) {
    const code = b.kind !== "DB";
    show(e, b.name, [
      {
        items: [
          { label: t("Otwórz"), run: () => open(b) },
          ...(code ? [{ label: t("Wywołania…"), run: () => onOpenProgramCalls?.(b.key) }] : []),
          ...(b.kind === "OB" || b.instance ? [] : [{ label: t("Nazwa, numer, grupa…"), run: () => (question = { what: "change", key: b.key }) }]),
        ],
      },
      ...(b.kind === "OB" || b.instance || !siemens.groups.length
        ? []
        : [
            {
              title: t("Przenieś do grupy"),
              items: ["", ...siemens.groups].map((g) => ({
                label: g ? g.replaceAll("/", " / ") : t("Program blocks"),
                checked: b.group === g,
                run: () => siemens.move(b.key, g),
              })),
            },
          ]),
      ...(b.kind === "OB" || b.instance || b.name === DATA_BLOCK
        ? []
        : [{ items: [{ label: t("Usuń…"), danger: true, run: () => void removeBlock(b) }] }]),
    ]);
  }

  async function newTable() {
    const name = await askName(t("Nowa tabela tagów"), t("Nazwa tabeli"), "", siemens.tables);
    if (name) plc.message = siemens.addTable(name) || t("Tabela tagów: {0}", name);
  }

  function tableMenu(e: MouseEvent, table: string) {
    show(e, table, [
      {
        items: [
          {
            label: t("Zmień nazwę…"),
            run: async () => {
              const name = await askName(t("Zmiana nazwy tabeli"), t("Nazwa tabeli"), table, siemens.tables);
              if (name) plc.message = (await siemens.renameTable(table, name)) || t("Tabela tagów: {0}", name);
            },
          },
          { label: t("Usuń tabelę (tagi zostają)"), danger: true, run: () => void siemens.removeTable(table) },
        ],
      },
    ]);
  }

  function drop(e: DragEvent, group: string) {
    e.preventDefault();
    e.stopPropagation();
    if (dragged) siemens.move(dragged, group);
    dragged = "";
    over = null;
  }
</script>

{#snippet folder(key: string, label: string, depth: number, icon: "folder" | "tag" | "cpu", meta = "")}
  <span class="indent" style:width="{depth * 14}px"></span>
  <span class="chev" class:shut={!isOpen(key)}><Icon name="chevron-down" size={12} /></span>
  <span class="nav-ico"><Icon name={icon === "folder" && isOpen(key) ? "folder-open" : icon} size={14} /></span>
  <span class="nav-label">{label}</span>
  {#if meta}<span class="nav-meta">{meta}</span>{/if}
{/snippet}

{#snippet block(b: Block, depth: number)}
  {@const wrong = b.kind === "OB" && errors.length > 0}
  <button
    type="button"
    class="nav-item leaf"
    class:active={isActive(b)}
    class:error={wrong}
    draggable={b.kind !== "OB" && !b.instance}
    title={wrong ? errors[0] : `${b.name} [${b.kind}${b.number}]`}
    onclick={() => open(b)}
    ondblclick={() => {
      if (b.kind !== "OB" && !b.instance) question = { what: "change", key: b.key };
    }}
    oncontextmenu={(e) => blockMenu(e, b)}
    ondragstart={(e) => {
      dragged = b.key;
      e.dataTransfer?.setData("text/plain", b.name);
    }}
    ondragend={() => ((dragged = ""), (over = null))}
  >
    <span class="indent" style:width="{depth * 14 + 12}px"></span>
    <span class="nav-ico kind-{b.kind}"><Icon name={b.kind === "OB" ? "file" : b.kind === "FC" ? "layers" : "table"} size={14} /></span>
    <span class="nav-label">{b.name}</span>
    {#if isActive(b) && b.kind !== "DB" && plc.programDirty}<span class="dirty-dot" title={t("Niezapisane zmiany")}></span>{/if}
    <span class="nav-meta">{b.kind}{b.number}</span>
  </button>
{/snippet}

{#snippet inside(path: string, depth: number)}
  {#each siemens.children(path) as name (name)}
    {@const full = path ? `${path}/${name}` : name}
    <button
      type="button"
      class="nav-item"
      class:over={over === full}
      aria-expanded={isOpen(`g:${full}`)}
      onclick={() => toggle(`g:${full}`)}
      oncontextmenu={(e) => groupMenu(e, full)}
      ondragover={(e) => {
        e.preventDefault();
        over = full;
      }}
      ondragleave={() => (over = null)}
      ondrop={(e) => drop(e, full)}
    >
      {@render folder(`g:${full}`, name, depth, "folder")}
    </button>
    {#if isOpen(`g:${full}`)}{@render inside(full, depth + 1)}{/if}
  {/each}
  {#each own.filter((b) => b.group === path) as b (b.key)}{@render block(b, depth)}{/each}
{/snippet}

<div class="nav-group tree">
  <div class="head">
    <button
      type="button"
      class="nav-item"
      class:over={over === ""}
      aria-expanded={isOpen("blocks")}
      onclick={() => toggle("blocks")}
      oncontextmenu={(e) => groupMenu(e, "")}
      ondragover={(e) => {
        e.preventDefault();
        over = "";
      }}
      ondragleave={() => (over = null)}
      ondrop={(e) => drop(e, "")}
    >
      {@render folder("blocks", t("Program blocks"), 0, "folder")}
    </button>
    <button type="button" class="icon-btn" title={t("Dodaj blok albo grupę")} aria-label={t("Dodaj blok albo grupę")} onclick={(e) => groupMenu(e, "")}>
      <Icon name="plus" size={13} />
    </button>
  </div>
  {#if isOpen("blocks")}
    {@render inside("", 1)}
    {#if system.length}
      <button type="button" class="nav-item" aria-expanded={isOpen("sys:")} title={t("Pamięć timerów i liczników")} onclick={() => toggle("sys:")}>
        {@render folder("sys:", t("System blocks"), 1, "cpu", String(system.length))}
      </button>
      {#if isOpen("sys:")}{#each system as b (b.key)}{@render block(b, 2)}{/each}{/if}
    {/if}
    {#if wanted && !own.length && !system.length}<p class="nav-empty">{t("Żaden blok nie pasuje do „{0}”.", search)}</p>{/if}
  {/if}

  <div class="head">
    <button type="button" class="nav-item" aria-expanded={isOpen("tags")} onclick={() => toggle("tags")}>
      {@render folder("tags", t("PLC tags"), 0, "tag")}
    </button>
    <button type="button" class="icon-btn" title={t("Dodaj tabelę tagów")} aria-label={t("Dodaj tabelę tagów")} onclick={newTable}>
      <Icon name="plus" size={13} />
    </button>
  </div>
  {#if isOpen("tags")}
    {#each [null, "", ...siemens.tables] as table (table)}
      <button
        type="button"
        class="nav-item leaf"
        class:active={plc.view === "tags" && siemens.openTable === table}
        onclick={() => siemens.showTable(table)}
        oncontextmenu={(e) => {
          if (table) tableMenu(e, table);
        }}
      >
        <span class="indent" style:width="26px"></span>
        <span class="nav-ico"><Icon name={table === null ? "eye" : "table"} size={14} /></span>
        <span class="nav-label">{table === null ? t("Show all tags") : table || DEFAULT_TABLE()}</span>
        <span class="nav-meta">{table === null ? plc.symbols.filter(isPlcTag).length : inTable(table)}</span>
      </button>
    {/each}
  {/if}
</div>

{#if menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/if}
{#if question}<BlockDialog {question} onClose={() => (question = null)} />{/if}

<style>
  .tree {
    grid-template-columns: minmax(0, 1fr);
    padding: 0 6px;
    display: grid;
    gap: 1px;
  }
  .tree .nav-item {
    padding-left: 6px;
    gap: 5px;
    text-align: left;
  }
  .head {
    position: relative;
  }
  .head .nav-item {
    font-weight: 600;
  }
  .head .icon-btn {
    position: absolute;
    right: 4px;
    top: 3px;
    width: 22px;
    height: 22px;
  }
  .indent {
    flex-shrink: 0;
  }
  .chev {
    display: inline-flex;
    color: var(--text-muted);
    transition: transform 0.12s ease;
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .over {
    background: var(--accent-soft);
    border-color: var(--accent);
  }
  .leaf:not(.active) .kind-OB {
    color: var(--s7-ob);
  }
  .leaf:not(.active) .kind-FC {
    color: var(--s7-fc);
  }
  .leaf:not(.active) .kind-DB {
    color: var(--s7-db);
  }
</style>
