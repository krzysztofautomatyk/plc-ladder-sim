<script lang="ts">
  /** Project-centric navigator: favorites above the active project tree. */
  import { plc } from "../shared/stores/plc.svelte";
  import Icon from "../shared/components/Icon.svelte";
  import MirrorTree from "../features/mirror/MirrorTree.svelte";
  import { mirror } from "../features/mirror/mirror.svelte";
  import { navLayout } from "./navLayout.svelte";
  import ProjectTree from "../features/siemens/ProjectTree.svelte";
  import { tia } from "../shared/stores/tia.svelte";
  import { dialogs } from "../shared/stores/dialogs.svelte";
  import { askDeleteProject } from "./projectActions";
  import { askNewProject } from "./newProject.svelte";
  import type { ThemeMode } from "../shared/lib/types";

  interface Props {
    onOpenProgramCalls?: (programId: string) => void;
  }
  let { onOpenProgramCalls }: Props = $props();

  let collapsed = $state(false);
  let search = $state("");
  let open = $state({ programs: true, watch: true, tags: true });
  let ctx = $state<{ x: number; y: number; kind: "project" | "program" | "watch"; id: string } | null>(null);
  let dragId = $state<string | null>(null);
  let dragOver = $state<string | null>(null);
  let settingsOpen = $state(false);
  let rootEl = $state<HTMLElement | null>(null);

  const activeProject = $derived(plc.projects.find((p) => p.id === plc.activeProjectId) ?? null);
  const graphErrors = $derived(plc.programGraphErrors);
  const siemens = $derived(plc.controller === "siemens");
  const filtering = $derived(search.trim().length > 0);

  function matches(text: string): boolean {
    if (!filtering) return true;
    return text.toLowerCase().includes(search.trim().toLowerCase());
  }

  const favoriteProjects = $derived(
    plc.favorites
      .map((id) => plc.projects.find((p) => p.id === id))
      .filter((p): p is NonNullable<typeof p> => !!p && matches(p.name)),
  );
  const otherProjects = $derived(
    plc.projects.filter((p) => !plc.favorites.includes(p.id ?? "") && matches(p.name)),
  );
  const visiblePrograms = $derived(
    plc.programs.filter((p) => p.kind === "main" || matches(p.name)),
  );
  const visibleWatch = $derived(plc.watchTables.filter((t) => matches(t.name)));
  const tagsVisible = $derived(
    matches("plc tags") || matches("inputs") || matches("outputs") || matches("internal"),
  );

  function openProject(id: string) {
    ctx = null;
    void plc.openProject(id);
  }

  function openContext(e: MouseEvent, kind: "project" | "program" | "watch", id: string) {
    e.preventDefault();
    e.stopPropagation();
    ctx = {
      x: Math.min(e.clientX, typeof window !== "undefined" ? window.innerWidth - 230 : e.clientX),
      y: Math.min(e.clientY, typeof window !== "undefined" ? window.innerHeight - 250 : e.clientY),
      kind,
      id,
    };
  }

  const PROMPTS = {
    renameProject: { title: "Zmiana nazwy projektu", label: "Nazwa projektu" },
    renameProgram: { title: "Zmiana nazwy programu", label: "Nazwa programu" },
    renameWatch: { title: "Zmiana nazwy tabeli", label: "Nazwa tabeli Watch / Force" },
  };

  async function promptFor(kind: keyof typeof PROMPTS, id = "") {
    ctx = null;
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
      ...PROMPTS[kind],
      value: current ?? "",
      maxlength: kind === "renameProgram" ? 60 : 80,
      check: (text) => (others.includes(text.toLowerCase()) ? "Ta nazwa jest już zajęta." : null),
    });
    if (!name) return;
    if (kind === "renameProject") plc.renameProject(id, name);
    else if (kind === "renameProgram") plc.renameProgram(id, name);
    else plc.renameWatchTable(id, name);
  }

  function toggleFavorite(id: string) {
    plc.toggleFavorite(id);
    ctx = null;
  }

  function openWatch(id: string) {
    plc.openWatchTable(id);
    if (plc.view !== "ladder") plc.setView("ladder");
  }

  function onDragStart(e: DragEvent, id: string) {
    dragId = id;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", id);
    }
  }

  function onDropFavorite(e: DragEvent, targetId: string) {
    e.preventDefault();
    const from = dragId ?? e.dataTransfer?.getData("text/plain") ?? "";
    if (from && from !== targetId) plc.reorderFavorite(from, targetId);
    dragId = null;
    dragOver = null;
  }

  function onWindowPointer(e: PointerEvent) {
    const target = e.target as Node | null;
    if (ctx && rootEl && target && rootEl.contains(target)) return;
    if (ctx) ctx = null;
    if (settingsOpen && rootEl && target && !rootEl.contains(target)) settingsOpen = false;
  }

  function cycleTheme(mode: ThemeMode) {
    plc.setTheme(mode);
  }


  // ── Size ────────────────────────────────────────────────────────────────────
  /** With an imported project the tree needs the room more than the list of projects. */
  const listsOpen = $derived(filtering || (navLayout.lists ?? !mirror.id));
  let resizing = $state(false);
  function startResize(e: PointerEvent) {
    e.preventDefault();
    const left = rootEl?.getBoundingClientRect().left ?? 0;
    resizing = true;
    const move = (ev: PointerEvent) => navLayout.resize(ev.clientX - left, window.innerWidth);
    const up = () => {
      resizing = false;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }
</script>

<svelte:window onpointerdown={onWindowPointer} onkeydown={(e) => { if (e.key === "Escape") { ctx = null; settingsOpen = false; } }} />

{#if collapsed}
  <aside class="nav-panel collapsed" bind:this={rootEl}>
    <button
      type="button"
      class="icon-btn"
      title="Show Project Navigator"
      aria-label="Show Project Navigator"
      onclick={() => (collapsed = false)}
    >
      <Icon name="sidebar" size={16} />
    </button>
    <button
      type="button"
      class="icon-btn"
      title="Expand and focus search"
      aria-label="Expand and focus search"
      onclick={() => {
        collapsed = false;
        queueMicrotask(() => {
          rootEl?.querySelector<HTMLInputElement>(".nav-search input")?.focus();
        });
      }}
    >
      <Icon name="search" size={15} />
    </button>
  </aside>
{:else}
  <aside class="nav-panel" class:resizing style:width={navLayout.width ? `${navLayout.width}px` : undefined} bind:this={rootEl}>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="nav-resizer"
      role="separator"
      aria-orientation="vertical"
      aria-label="Szerokość nawigatora"
      aria-valuenow={navLayout.width || 252}
      tabindex="0"
      title="Przeciągnij, aby zmienić szerokość; dwa razy, aby rozszerzyć albo przywrócić"
      onpointerdown={startResize}
      ondblclick={() => navLayout.toggleWide(window.innerWidth)}
      onkeydown={(e) => {
        const step = e.key === "ArrowRight" ? 20 : e.key === "ArrowLeft" ? -20 : 0;
        if (!step) return;
        e.preventDefault();
        navLayout.resize((rootEl?.offsetWidth ?? 252) + step, window.innerWidth);
      }}
    ></div>
    <div class="nav-header">
      <span class="nav-title">Project Navigator</span>
      <div class="nav-header-actions">
        <button
          type="button"
          class="icon-btn"
          title="New project"
          aria-label="New project"
          onclick={() => askNewProject()}
        >
          <Icon name="plus" size={16} />
        </button>
        <button
          type="button"
          class="icon-btn"
          title="Active project actions"
          aria-label="Active project actions"
          onclick={(e) => {
            const active = plc.projects.find((p) => p.id === plc.activeProjectId);
            if (active?.id) openContext(e, "project", active.id);
          }}
        >
          <Icon name="more" size={16} />
        </button>
        <button
          type="button"
          class="icon-btn"
          title="Hide Project Navigator"
          aria-label="Hide Project Navigator"
          onclick={() => (collapsed = true)}
        >
          <Icon name="chevron-left" size={15} />
        </button>
      </div>
    </div>

    <div class="nav-search">
      <Icon name="search" size={13} />
      <input
        type="search"
        placeholder="Search projects, programs, tables…"
        aria-label="Search project navigator"
        bind:value={search}
      />
    </div>

    <div class="nav-scroll">
      <button type="button" class="nav-section-title fold" aria-expanded={listsOpen} title={listsOpen ? "Zwiń listę projektów" : "Pokaż listę projektów"} onclick={() => navLayout.set({ lists: !listsOpen })}>
        <span class="chev" class:shut={!listsOpen}><Icon name="chevron-down" size={11} /></span>
        <Icon name="star-filled" size={11} />
        {#if listsOpen}Favorite Projects{#if favoriteProjects.length}<span class="count">({favoriteProjects.length})</span>{/if}
        {:else}All projects <span class="count">({favoriteProjects.length + otherProjects.length})</span>{/if}
      </button>
      {#if listsOpen}
      {#if favoriteProjects.length === 0 && !filtering}
        <p class="nav-empty">No favorites yet — right-click a project to pin it.</p>
      {/if}
      <ul class="fav-list">
        {#each favoriteProjects as project (project.id)}
          {@const pid = project.id ?? ""}
          {@const active = plc.activeProjectId === pid}
          <li>
            <button
              type="button"
              class="fav-item"
              class:active
              class:dragging={dragId === pid}
              class:drop-target={dragOver === pid && dragId !== pid}
              draggable="true"
              title={`Open ${project.name}${active ? " (active project)" : ""}`}
              onclick={() => openProject(pid)}
              oncontextmenu={(e) => openContext(e, "project", pid)}
              ondragstart={(e) => onDragStart(e, pid)}
              ondragover={(e) => {
                e.preventDefault();
                dragOver = pid;
              }}
              ondragleave={() => {
                if (dragOver === pid) dragOver = null;
              }}
              ondrop={(e) => onDropFavorite(e, pid)}
              ondragend={() => {
                dragId = null;
                dragOver = null;
              }}
            >
              <span class="fav-star"><Icon name="star-filled" size={13} /></span>
              <span class="fav-name">{project.name}</span>
              {#if project.controller === "siemens"}<span class="nav-meta" title="Projekt Siemens S7">S7</span>{/if}
              {#if active && (plc.programDirty || plc.watchDirty)}
                <span class="fav-dirty" title="Unsaved changes"></span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if otherProjects.length > 0}
        <div class="nav-section-title">Projects <span class="count">({otherProjects.length})</span></div>
        <ul class="fav-list">
          {#each otherProjects as project (project.id)}
            {@const pid = project.id ?? ""}
            <li>
              <button
                type="button"
                class="fav-item"
                class:active={plc.activeProjectId === pid}
                title={`Open ${project.name}`}
                onclick={() => openProject(pid)}
                oncontextmenu={(e) => openContext(e, "project", pid)}
              >
                <span class="fav-star unfilled"><Icon name="star" size={13} /></span>
                <span class="fav-name">{project.name}</span>
              {#if project.controller === "siemens"}<span class="nav-meta" title="Projekt Siemens S7">S7</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      {/if}

      <div class="nav-divider"></div>

      {#if activeProject || plc.activeProjectId}
        <div class="nav-project-heading">
          Active Project
          <strong title={plc.projectName}>{plc.projectName}</strong>
        </div>

        {#if siemens}
          {#if mirror.id}
            <MirrorTree {search} />
            <div class="nav-section-title">Program do symulacji</div>
          {/if}
          <ProjectTree {search} {onOpenProgramCalls} />
        {:else}
        <div class="nav-group">
          <button
            type="button"
            class="nav-group-row"
            class:collapsed={!open.programs}
            aria-expanded={open.programs}
            onclick={() => (open.programs = !open.programs)}
          >
            <span class="chev"><Icon name="chevron-down" size={12} /></span>
            <Icon name="folder-open" size={14} />
            <span>PLC Programs</span>
            <span class="group-spacer"></span>
          </button>
          <button
            type="button"
            class="group-add-fab"
            hidden={!open.programs}
            title="New PLC program"
            aria-label="New PLC program"
            onclick={(e) => {
              e.stopPropagation();
              plc.addProgram();
            }}
          >
            <Icon name="plus" size={13} />
          </button>
          {#if open.programs}
            <div class="nav-items">
              {#each visiblePrograms as unit (unit.id)}
                {@const active = plc.view === "ladder" && plc.activeProgramId === unit.id}
                {@const invalid = graphErrors.length > 0 && unit.kind === "main"}
                <button
                  type="button"
                  class="nav-item"
                  class:active
                  class:error={invalid}
                  title={unit.kind === "main"
                    ? "Main — mandatory entry point"
                    : `${unit.name} — ${unit.program.rungs.length} networks`}
                  onclick={() => plc.selectProgram(unit.id)}
                  oncontextmenu={(e) => openContext(e, "program", unit.id)}
                >
                  <span class="nav-ico">
                    <Icon name={unit.kind === "main" ? "file" : "layers"} size={14} />
                  </span>
                  <span class="nav-label">{unit.name}</span>
                  {#if unit.kind === "main"}
                    <span class="nav-meta">ENTRY</span>
                  {:else if active && plc.programDirty}
                    <span class="dirty-dot" title="Unsaved edits"></span>
                  {/if}
                  {#if invalid}
                    <span class="nav-warn" title={graphErrors[0]}><Icon name="warning" size={13} /></span>
                  {/if}
                </button>
              {/each}
              {#if visiblePrograms.length === 0}
                <p class="nav-empty">No programs match “{search}”.</p>
              {/if}
            </div>
          {/if}
        </div>
        {/if}

        <div class="nav-group">
          <button
            type="button"
            class="nav-group-row"
            class:collapsed={!open.watch}
            aria-expanded={open.watch}
            onclick={() => (open.watch = !open.watch)}
          >
            <span class="chev"><Icon name="chevron-down" size={12} /></span>
            <Icon name="eye" size={14} />
            <span>Watch / Force Tables ({plc.watchTables.length})</span>
            <span class="group-spacer"></span>
          </button>
          <button
            type="button"
            class="group-add-fab"
            hidden={!open.watch}
            title="New Watch / Force table"
            aria-label="New Watch / Force table"
            onclick={() => {
              plc.addWatchTable();
              if (plc.view === "watch") plc.setView("ladder");
            }}
          >
            <Icon name="plus" size={13} />
          </button>
          {#if open.watch}
            <div class="nav-items">
              {#each visibleWatch as t (t.id)}
                {@const active =
                  plc.selectedWatchTableId === t.id && plc.view === "watch"}
                <button
                  type="button"
                  class="nav-item"
                  class:active
                  title={`${t.name} — ${t.sections.length} groups · ${t.sections.reduce((n, s) => n + s.items.length, 0)} variables`}
                  onclick={() => openWatch(t.id)}
                  oncontextmenu={(e) => openContext(e, "watch", t.id)}
                >
                  <span class="nav-ico"><Icon name="table" size={14} /></span>
                  <span class="nav-label">{t.name || "(unnamed table)"}</span>
                </button>
              {/each}
              {#if visibleWatch.length === 0}
                <p class="nav-empty">No tables match “{search}”.</p>
              {/if}
            </div>
          {/if}
        </div>

        <div class="nav-items">
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "regmap"}
            title="Modbus Register Map — one per project"
            onclick={() => plc.setView("regmap")}
          >
            <span class="nav-ico"><Icon name="map" size={14} /></span>
            <span class="nav-label">Modbus Register Map</span>
          </button>
        </div>

        {#if !siemens}
        <div class="nav-group">
          <button
            type="button"
            class="nav-group-row"
            class:collapsed={!open.tags}
            aria-expanded={open.tags}
            onclick={() => (open.tags = !open.tags)}
          >
            <span class="chev"><Icon name="chevron-down" size={12} /></span>
            <Icon name="tag" size={14} />
            <span>PLC Tags</span>
            <span class="group-spacer"></span>
            <span class="nav-meta">{plc.symbols.length}</span>
          </button>
          {#if open.tags}
            <div class="nav-items">
              {#if tagsVisible}
                <button
                  type="button"
                  class="nav-item sub"
                  class:active={plc.view === "tags"}
                  onclick={() => plc.setView("tags")}
                >
                  <span class="nav-ico"><Icon name="layers" size={13} /></span>
                  <span class="nav-label">Inputs / Outputs / Internal</span>
                </button>
                <button
                  type="button"
                  class="nav-item sub"
                  onclick={() => plc.setView("tags")}
                >
                  <span class="nav-ico"><Icon name="tag" size={13} /></span>
                  <span class="nav-label">Tag Table</span>
                </button>
              {/if}
            </div>
          {/if}
        </div>
        {/if}

        <div class="nav-items nav-bottom-items">
          {#if siemens}
            <button
              type="button"
              class="nav-item"
              class:active={plc.view === "tia"}
              title="Transfer programu do TIA Portal i z powrotem"
              onclick={() => plc.setView("tia")}
            >
              <span class="nav-ico"><Icon name="swap" size={14} /></span>
              <span class="nav-label">TIA Portal</span>
              {#if tia.waiting.length}<span class="nav-meta">{tia.waiting.length}</span>{/if}
            </button>
          {/if}
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "memory"}
            title="Live process image (I / Q / M / R / MR)"
            onclick={() => plc.setView("memory")}
          >
            <span class="nav-ico"><Icon name="cpu" size={14} /></span>
            <span class="nav-label">Process Image</span>
          </button>
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "alloc"}
            title="Memory allocation"
            onclick={() => plc.setView("alloc")}
          >
            <span class="nav-ico"><Icon name="memory" size={14} /></span>
            <span class="nav-label">Memory Allocation</span>
          </button>
        </div>
      {:else}
        <div class="no-project">
          <Icon name="folder-open" size={26} />
          <strong>No project open</strong>
          <p>Select a favorite project or create a new project to start.</p>
          <button type="button" class="tia-btn tia-btn-primary" onclick={() => askNewProject()}>
            <Icon name="plus" size={14} /> New project
          </button>
        </div>
      {/if}
    </div>

    <div class="nav-footer">
      <button
        type="button"
        class="icon-btn"
        class:active={settingsOpen}
        title="Workspace settings (theme, Auto Save)"
        aria-label="Workspace settings"
        onclick={() => {
          ctx = null;
          settingsOpen = !settingsOpen;
        }}
      >
        <Icon name="settings" size={15} />
      </button>
      <button
        type="button"
        class="icon-btn"
        title="Refresh live forces and tags"
        aria-label="Refresh live forces and tags"
        onclick={() => {
          void plc.refreshSymbols();
          plc.message = "Refreshed live state";
        }}
      >
        <Icon name="refresh" size={15} />
      </button>
      <span class="nav-footer-spacer"></span>
      <button
        type="button"
        class="icon-btn"
        title="Hide Project Navigator"
        aria-label="Hide Project Navigator"
        onclick={() => (collapsed = true)}
      >
        <Icon name="sidebar" size={15} />
      </button>

      {#if settingsOpen}
        <div class="ctx-menu settings-menu" role="menu" aria-label="Workspace settings">
          <div class="menu-title">Theme</div>
          {#each ["system", "light", "dark"] as const as mode}
            <button
              type="button"
              role="menuitemradio"
              aria-checked={plc.theme === mode}
              onclick={() => cycleTheme(mode)}
            >
              <Icon name={mode === "system" ? "monitor" : mode === "light" ? "sun" : "moon"} size={14} />
              <span>{mode === "system" ? "System theme" : mode === "light" ? "Light theme" : "Dark theme"}</span>
              {#if plc.theme === mode}<span class="check-mark">✓</span>{/if}
            </button>
          {/each}
          <div class="menu-sep"></div>
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={plc.autoSaveEnabled}
            onclick={() => (plc.autoSaveEnabled = !plc.autoSaveEnabled)}
          >
            <Icon name="save" size={14} />
            <span>Auto Save</span>
            {#if plc.autoSaveEnabled}<span class="check-mark">✓</span>{/if}
          </button>
        </div>
      {/if}
    </div>

    {#if ctx}
      <div class="ctx-menu" role="menu" style="left:{ctx.x}px; top:{ctx.y}px">
        {#if ctx.kind === "project"}
          <button type="button" role="menuitem" onclick={() => openProject(ctx!.id)}>
            <Icon name="folder-open" size={14} /> Open project
          </button>
          <button type="button" role="menuitem" onclick={() => toggleFavorite(ctx!.id)}>
            <Icon name={plc.favorites.includes(ctx.id) ? "star-filled" : "star"} size={14} />
            {plc.favorites.includes(ctx.id) ? "Remove from favorites" : "Add to favorites"}
          </button>
          <button type="button" role="menuitem" onclick={() => { void plc.duplicateProject(ctx!.id); ctx = null; }}>
            <Icon name="copy" size={14} /> Duplicate project
          </button>
          <div class="menu-sep"></div>
          <button type="button" role="menuitem" onclick={() => promptFor("renameProject", ctx!.id)}>
            <Icon name="edit" size={14} /> Rename project…
          </button>
          <button
            type="button"
            role="menuitem"
            class="danger"
            onclick={() => {
              const id = ctx!.id;
              ctx = null;
              void askDeleteProject(id);
            }}
          >
            <Icon name="trash" size={14} /> Delete project
          </button>
        {:else if ctx.kind === "program"}
          {@const unit = plc.programs.find((p) => p.id === ctx!.id)}
          <button
            type="button"
            role="menuitem"
            disabled={!unit || unit.kind === "main"}
            onclick={() => promptFor("renameProgram", ctx!.id)}
          >
            <Icon name="edit" size={14} /> Rename program…
          </button>
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              const id = ctx!.id;
              ctx = null;
              onOpenProgramCalls?.(id);
            }}
          >
            <Icon name="layers" size={14} /> Program calls…
          </button>
          <div class="menu-sep"></div>
          <button type="button" role="menuitem" onclick={() => { ctx = null; plc.addProgram(); }}>
            <Icon name="plus" size={14} /> New PLC program
          </button>
          <button
            type="button"
            role="menuitem"
            class="danger"
            disabled={!unit || unit.kind === "main"}
            onclick={() => {
              const id = ctx!.id;
              ctx = null;
              plc.removeProgram(id);
            }}
          >
            <Icon name="trash" size={14} /> Delete program
          </button>
        {:else if ctx.kind === "watch"}
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              const id = ctx!.id;
              ctx = null;
              openWatch(id);
            }}
          >
            <Icon name="eye" size={14} /> Open in Watch / Force panel
          </button>
          <button type="button" role="menuitem" onclick={() => promptFor("renameWatch", ctx!.id)}>
            <Icon name="edit" size={14} /> Rename table…
          </button>
          <button
            type="button"
            role="menuitem"
            class="danger"
            onclick={() => {
              const id = ctx!.id;
              ctx = null;
              plc.removeWatchTable(id);
            }}
          >
            <Icon name="trash" size={14} /> Delete table
          </button>
        {/if}
      </div>
    {/if}

  </aside>
{/if}

<style>
  .nav-panel {
    position: relative;
  }
  .group-add-fab {
    position: absolute;
    right: 12px;
    margin-top: -25px;
    display: inline-grid;
    place-items: center;
    width: 21px;
    height: 21px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    padding: 0;
  }
  .group-add-fab[hidden] {
    display: none;
  }
  .group-add-fab:hover {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .nav-group {
    position: relative;
  }
  .fav-star.unfilled {
    color: var(--text-faint);
  }
  .nav-bottom-items {
    margin-top: 4px;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
  }
  .no-project {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 5px;
    padding: 28px 20px;
    color: var(--text-muted);
    font-size: 11.5px;
  }
  .no-project strong {
    color: var(--text-strong);
    font-size: 13px;
  }
  .no-project p {
    margin: 0 0 8px;
  }
  .nav-footer {
    position: relative;
  }
  .nav-footer-spacer {
    flex: 1;
  }
  .settings-menu {
    position: absolute;
    left: 8px;
    bottom: 38px;
    top: auto;
    min-width: 200px;
  }
</style>
