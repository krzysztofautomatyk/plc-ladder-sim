<script lang="ts">
  /** Project-centric navigator: favorites above the active project tree. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import MirrorTree from "../../features/mirror/MirrorTree.svelte";
  import { github } from "../../features/github/github.svelte";
  import { mirror } from "../../features/mirror/mirror.svelte";
  import { shell } from "../shell/shell.svelte";
  import { navLayout } from "./navLayout.svelte";
  import ProjectTree from "../../features/siemens/ProjectTree.svelte";
  import { tia } from "../../features/tia/tia.svelte";
  import { askNewProject } from "../../features/projects/newProject.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import NavigatorFooter from "./NavigatorFooter.svelte";
  import ProgramGroup from "./ProgramGroup.svelte";
  import ProjectLists from "./ProjectLists.svelte";
  import WatchGroup from "./WatchGroup.svelte";
  import { navigatorMenu, type NavigatorEntry } from "./navigatorMenus";
  import "./navGroup.css";

  interface Props {
    onOpenProgramCalls?: (programId: string) => void;
  }
  let { onOpenProgramCalls }: Props = $props();

  let collapsed = $state(false);
  let search = $state("");
  let tagsOpen = $state(true);
  let menu = $state.raw<MenuRequest | null>(null);
  let rootEl = $state<HTMLElement | null>(null);

  const activeProject = $derived(plc.projects.find((p) => p.id === plc.activeProjectId) ?? null);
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
  const tagsVisible = $derived(
    matches("plc tags") || matches("inputs") || matches("outputs") || matches("internal"),
  );

  /** A project with an S7 program shows one program. A ladder beside it only when somebody has drawn or named something there. */
  const ladderToo = $derived(plc.symbols.length > 0 || plc.programs.some((p) => p.program.rungs.length > 0));
  let ladderOpen = $state(false);
  const ladderShown = $derived(ladderOpen || filtering);
  const more = $derived([
    { view: "tia" as const, label: "TIA Portal", icon: "swap" as const, title: t("Transfer programu do TIA Portal i z powrotem"), meta: tia.waiting.length ? String(tia.waiting.length) : "" },
    { view: "github" as const, label: "GitHub", icon: "github" as const, title: github.summary ? t("GitHub: {0}", github.summary) : t("Wyślij projekt na GitHub i śledź zmiany"), meta: github.link?.changes.length ? String(github.link.changes.length) : "" },
  ]);

  function openContext(e: MouseEvent, kind: NavigatorEntry, id: string) {
    e.preventDefault();
    e.stopPropagation();
    menu = {
      x: e.clientX,
      y: e.clientY,
      label: t("Project navigator"),
      sections: navigatorMenu(kind, id, (program) => onOpenProgramCalls?.(program)),
    };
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

{#if collapsed}
  <aside class="nav-panel collapsed" bind:this={rootEl}>
    <button
      type="button"
      class="icon-btn"
      title={t("Show Project Navigator")}
      aria-label={t("Show Project Navigator")}
      onclick={() => (collapsed = false)}
    >
      <Icon name="sidebar" size={16} />
    </button>
    <button
      type="button"
      class="icon-btn"
      title={t("Expand and focus search")}
      aria-label={t("Expand and focus search")}
      onclick={() => {
        collapsed = false;
        queueMicrotask(() => {
          rootEl?.querySelector<HTMLInputElement>(".nav-search input")?.focus();
        });
      }}
    >
      <Icon name="search" size={16} />
    </button>
  </aside>
{:else}
  <aside class="nav-panel" class:resizing style:width={navLayout.width ? t("{0}px", navLayout.width) : undefined} bind:this={rootEl}>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="nav-resizer"
      role="separator"
      aria-orientation="vertical"
      aria-label={t("Szerokość nawigatora")}
      aria-valuenow={navLayout.width || 272}
      tabindex="0"
      title={t("Przeciągnij, aby zmienić szerokość; dwa razy, aby rozszerzyć albo przywrócić")}
      onpointerdown={startResize}
      ondblclick={() => navLayout.toggleWide(window.innerWidth)}
      onkeydown={(e) => {
        const step = e.key === "ArrowRight" ? 20 : e.key === "ArrowLeft" ? -20 : 0;
        if (!step) return;
        e.preventDefault();
        navLayout.resize((rootEl?.offsetWidth ?? 272) + step, window.innerWidth);
      }}
    ></div>
    <div class="nav-header">
      <span class="nav-title">{t("Project Navigator")}</span>
      <div class="nav-header-actions">
        <button
          type="button"
          class="icon-btn"
          title={t("New project")}
          aria-label={t("New project")}
          onclick={() => askNewProject()}
        >
          <Icon name="plus" size={16} />
        </button>
        <button
          type="button"
          class="icon-btn"
          title={t("Active project actions")}
          aria-label={t("Active project actions")}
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
          title={t("Hide Project Navigator")}
          aria-label={t("Hide Project Navigator")}
          onclick={() => (collapsed = true)}
        >
          <Icon name="chevron-left" size={16} />
        </button>
      </div>
    </div>

    <div class="nav-search">
      <Icon name="search" size={16} />
      <input
        type="search"
        placeholder={t("Search projects, programs, tables…")}
        aria-label={t("Search project navigator")}
        bind:value={search}
      />
    </div>

    <div class="nav-scroll">
      <ProjectLists
        favorites={favoriteProjects}
        others={otherProjects}
        {filtering}
        open={listsOpen}
        onmenu={(e, id) => openContext(e, "project", id)}
      />

      <div class="nav-divider"></div>

      {#if activeProject || plc.activeProjectId}
        <div class="nav-project-heading">
          <strong title={plc.projectName}>{plc.projectName}</strong>
          <span class="state {shell.runState}" title={t("PLC run state")}><i aria-hidden="true"></i>{shell.ofS7 ? "S7" : "LAD"} · {shell.runState.toUpperCase()}</span>
        </div>

        {#if siemens}
          {#if mirror.id}<MirrorTree {search} {more} />{:else}<ProjectTree {search} {onOpenProgramCalls} />{/if}
        {:else}
          <ProgramGroup {search} {matches} onmenu={(e, id) => openContext(e, "program", id)} />
        {/if}

        <WatchGroup {search} {matches} onmenu={(e, id) => openContext(e, "watch", id)} />

        <div class="nav-items">
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "regmap"}
            title={t("Modbus Register Map — one per project")}
            onclick={() => plc.setView("regmap")}
          >
            <span class="nav-ico"><Icon name="map" size={16} /></span>
            <span class="nav-label">{t("Modbus Register Map")}</span>
          </button>
        </div>

        {#if !siemens}
        <div class="nav-group">
          <button
            type="button"
            class="nav-group-row"
            class:collapsed={!tagsOpen}
            aria-expanded={tagsOpen}
            onclick={() => (tagsOpen = !tagsOpen)}
          >
            <span class="chev"><Icon name="chevron-down" size={12} /></span>
            <Icon name="tag" size={16} />
            <span>{t("PLC Tags")}</span>
            <span class="group-spacer"></span>
            <span class="nav-meta">{plc.symbols.length}</span>
          </button>
          {#if tagsOpen}
            <div class="nav-items">
              {#if tagsVisible}
                <button
                  type="button"
                  class="nav-item sub"
                  class:active={plc.view === "tags"}
                  onclick={() => plc.setView("tags")}
                >
                  <span class="nav-ico"><Icon name="layers" size={16} /></span>
                  <span class="nav-label">{t("Inputs / Outputs / Internal")}</span>
                </button>
                <button
                  type="button"
                  class="nav-item sub"
                  onclick={() => plc.setView("tags")}
                >
                  <span class="nav-ico"><Icon name="tag" size={16} /></span>
                  <span class="nav-label">{t("Tag Table")}</span>
                </button>
              {/if}
            </div>
          {/if}
        </div>
        {/if}

        {#if mirror.id && ladderToo}
          <div class="nav-group">
            <button type="button" class="nav-group-row" class:collapsed={!ladderShown} aria-expanded={ladderShown} title={t("Drabinka narysowana obok programu S7. Ma własny sterownik i własne tagi.")} onclick={() => (ladderOpen = !ladderOpen)}>
              <span class="chev"><Icon name="chevron-down" size={12} /></span>
              <Icon name="layers" size={16} />
              <span>{t("Dodatkowa drabinka")}</span>
            </button>
            {#if ladderShown}<ProjectTree {search} {onOpenProgramCalls} />{/if}
          </div>
        {/if}

        {#if !mirror.id || ladderToo}
        <div class="nav-items nav-bottom-items">
          {#if !mirror.id}
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "github"}
            title={github.summary ? t("GitHub: {0}", github.summary) : t("Wyślij projekt na GitHub i śledź zmiany")}
            onclick={() => plc.setView("github")}
          >
            <span class="nav-ico"><Icon name="github" size={16} /></span>
            <span class="nav-label">GitHub</span>
          </button>
          {#if siemens}
            <button
              type="button"
              class="nav-item"
              class:active={plc.view === "tia"}
              title={t("Transfer programu do TIA Portal i z powrotem")}
              onclick={() => plc.setView("tia")}
            >
              <span class="nav-ico"><Icon name="swap" size={16} /></span>
              <span class="nav-label">TIA Portal</span>
              {#if tia.waiting.length}<span class="nav-meta">{tia.waiting.length}</span>{/if}
            </button>
          {/if}
          {/if}
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "memory"}
            title={t("Live process image (I / Q / M / R / MR)")}
            onclick={() => plc.setView("memory")}
          >
            <span class="nav-ico"><Icon name="cpu" size={16} /></span>
            <span class="nav-label">{t("Process Image")}</span>
          </button>
          <button
            type="button"
            class="nav-item"
            class:active={plc.view === "alloc"}
            title={t("Memory allocation")}
            onclick={() => plc.setView("alloc")}
          >
            <span class="nav-ico"><Icon name="memory" size={16} /></span>
            <span class="nav-label">{t("Memory Allocation")}</span>
          </button>
        </div>
        {/if}
      {:else}
        <div class="no-project">
          <Icon name="folder-open" size={24} />
          <strong>{t("No project open")}</strong>
          <p>{t("Select a favorite project or create a new project to start.")}</p>
          <Button kind="primary" onclick={() => askNewProject()}>
            <Icon name="plus" size={16} /> {t("New project")}
          </Button>
        </div>
      {/if}
    </div>

    <NavigatorFooter onhide={() => (collapsed = true)} />

    {#if menu}
      {#key menu}
        <ContextMenu {...menu} onClose={() => (menu = null)} />
      {/key}
    {/if}

  </aside>
{/if}

<style>
  .state {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--text-muted);
    font-size: 12px;
    white-space: nowrap;
  }
  .state i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-faint);
  }
  .state.run {
    color: var(--green-text);
  }
  .state.run i {
    background: var(--green);
  }
  .state.fault {
    color: var(--red-text);
  }
  .state.fault i {
    background: var(--red);
  }
  .nav-panel {
    position: relative;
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
    font-size: 12px;
  }
  .no-project strong {
    color: var(--text-strong);
    font-size: 14px;
  }
  .no-project p {
    margin: 0 0 8px;
  }
</style>
