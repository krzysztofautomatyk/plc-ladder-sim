<script lang="ts">
  /** Every project of the application, the one opened last on top. */
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Button from "../../shared/components/Button.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { projectHistory, when } from "./history";
  import { navigatorMenu } from "./navigatorMenus";

  let { onClose }: { onClose: () => void } = $props();
  let search = $state("");
  let menu = $state.raw<MenuRequest | null>(null);
  const shown = $derived(projectHistory().filter((p) => p.name.toLowerCase().includes(search.trim().toLowerCase())));

  async function open(id: string) {
    if (await plc.openProject(id)) onClose();
  }
  function more(e: MouseEvent, id: string, name: string) {
    e.preventDefault();
    menu = { x: e.clientX, y: e.clientY, label: name, sections: navigatorMenu("project", id, () => {}) };
  }
</script>

<Dialog title={t("Wszystkie projekty")} subtitle={t("Od ostatnio otwieranego")} width={620} {onClose}>
  <input type="search" data-autofocus placeholder={t("Szukaj projektu…")} aria-label={t("Szukaj projektu…")} bind:value={search} />
  <ul>
    {#each shown as p (p.id)}
      <li class:active={p.id === plc.activeProjectId}>
        <button type="button" class="project" onclick={() => void open(p.id)} oncontextmenu={(e) => more(e, p.id, p.name)}>
          <span class="name">{p.name}</span>
          <span class="kind">{p.kind}</span>
          <small>{p.id === plc.activeProjectId ? t("otwarty teraz") : when(p.at)}</small>
        </button>
        <button type="button" class="more" title={t("Zmień nazwę, powiel, usuń")} aria-label={t("Działania: {0}", p.name)} onclick={(e) => more(e, p.id, p.name)}><Icon name="more" size={16} /></button>
      </li>
    {:else}
      <li class="none">{t("Nie ma takiego projektu.")}</li>
    {/each}
  </ul>
  {#snippet footer()}<Button onclick={onClose}>{t("Zamknij")}</Button>{/snippet}
</Dialog>
{#if menu}{#key menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/key}{/if}

<style>
  input {
    width: 100%;
  }
  ul {
    max-height: 50vh;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }
  li {
    display: flex;
    border-bottom: 1px solid var(--border-subtle);
  }
  li.active {
    background: var(--bg-active);
  }
  li.none {
    padding: 12px;
    color: var(--text-muted);
  }
  button {
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  button:hover {
    background: var(--bg-hover);
  }
  .project {
    display: flex;
    flex: 1;
    gap: 12px;
    align-items: center;
    min-width: 0;
    min-height: 38px;
    padding: 0 10px;
    text-align: left;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind,
  small {
    color: var(--text-muted);
    font-size: 12px;
    white-space: nowrap;
  }
  .more {
    width: 38px;
  }
</style>
