<script lang="ts">
  /** The watch tables of the open project. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { openWatch } from "./navigatorMenus";
  import "./navGroup.css";

  let {
    search,
    matches,
    onmenu,
  }: {
    search: string;
    matches: (text: string) => boolean;
    onmenu: (e: MouseEvent, id: string) => void;
  } = $props();

  let open = $state(true);
  const visibleWatch = $derived(plc.watchTables.filter((table) => matches(table.name)));
</script>

<div class="nav-group">
  <button
    type="button"
    class="nav-group-row"
    class:collapsed={!open}
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <span class="chev"><Icon name="chevron-down" size={12} /></span>
    <Icon name="eye" size={14} />
    <span class="group-name">{t("Watch / Force Tables ({0})", plc.watchTables.length)}</span>
    <span class="group-spacer"></span>
    <span class="fab-room"></span>
  </button>
  <button
    type="button"
    class="group-add-fab"
    hidden={!open}
    title={t("New Watch / Force table")}
    aria-label={t("New Watch / Force table")}
    onclick={() => {
      plc.addWatchTable();
      if (plc.view === "watch") plc.setView("ladder");
    }}
  >
    <Icon name="plus" size={13} />
  </button>
  {#if open}
    <div class="nav-items">
      {#each visibleWatch as table (table.id)}
        {@const active =
          plc.selectedWatchTableId === table.id && plc.view === "watch"}
        <button
          type="button"
          class="nav-item"
          class:active
          title={t("{0} — {1} groups · {2} variables", table.name, table.sections.length, table.sections.reduce((n, s) => n + s.items.length, 0))}
          onclick={() => openWatch(table.id)}
          oncontextmenu={(e) => onmenu(e, table.id)}
        >
          <span class="nav-ico"><Icon name="table" size={14} /></span>
          <span class="nav-label">{table.name || t("(unnamed table)")}</span>
        </button>
      {/each}
      {#if visibleWatch.length === 0}
        <p class="nav-empty">{t("No tables match “{0}”.", search)}</p>
      {/if}
    </div>
  {/if}
</div>
