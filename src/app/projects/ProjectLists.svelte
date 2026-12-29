<script lang="ts">
  /** Favourite projects, which can be put in order, and the others below. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { ProjectFile } from "../../shared/types";
  import { navLayout } from "./navLayout.svelte";

  let {
    favorites: favoriteProjects,
    others: otherProjects,
    filtering,
    open: listsOpen,
    onmenu,
  }: {
    favorites: ProjectFile[];
    others: ProjectFile[];
    filtering: boolean;
    open: boolean;
    onmenu: (e: MouseEvent, id: string) => void;
  } = $props();

  let dragId = $state<string | null>(null);
  let dragOver = $state<string | null>(null);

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
</script>

<button type="button" class="nav-section-title fold" aria-expanded={listsOpen} title={listsOpen ? t("Zwiń listę projektów") : t("Pokaż listę projektów")} onclick={() => navLayout.set({ lists: !listsOpen })}>
  <span class="chev" class:shut={!listsOpen}><Icon name="chevron-down" size={11} /></span>
  <Icon name="star-filled" size={11} />
  {#if listsOpen}{t("Favorite Projects")}{#if favoriteProjects.length}<span class="count">({favoriteProjects.length})</span>{/if}
  {:else}{t("All projects")} <span class="count">({favoriteProjects.length + otherProjects.length})</span>{/if}
</button>
{#if listsOpen}
{#if favoriteProjects.length === 0 && !filtering}
  <p class="nav-empty">{t("No favorites yet — right-click a project to pin it.")}</p>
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
        title={t("Open {0}{1}", project.name, active ? t(" (active project)") : "")}
        onclick={() => void plc.openProject(pid)}
        oncontextmenu={(e) => onmenu(e, pid)}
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
        {#if project.controller === "siemens"}<span class="nav-meta" title={t("Projekt Siemens S7")}>S7</span>{/if}
        {#if active && (plc.programDirty || plc.watchDirty)}
          <span class="fav-dirty" title={t("Unsaved changes")}></span>
        {/if}
      </button>
    </li>
  {/each}
</ul>
{#if otherProjects.length > 0}
  <div class="nav-section-title">{t("Projects")} <span class="count">({otherProjects.length})</span></div>
  <ul class="fav-list">
    {#each otherProjects as project (project.id)}
      {@const pid = project.id ?? ""}
      <li>
        <button
          type="button"
          class="fav-item"
          class:active={plc.activeProjectId === pid}
          title={t("Open {0}", project.name)}
          onclick={() => void plc.openProject(pid)}
          oncontextmenu={(e) => onmenu(e, pid)}
        >
          <span class="fav-star unfilled"><Icon name="star" size={13} /></span>
          <span class="fav-name">{project.name}</span>
        {#if project.controller === "siemens"}<span class="nav-meta" title={t("Projekt Siemens S7")}>S7</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{/if}
{/if}

<style>
  .fav-star.unfilled {
    color: var(--text-faint);
  }
</style>
