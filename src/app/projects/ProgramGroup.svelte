<script lang="ts">
  /** The programs of the open project, Main first. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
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
  const graphErrors = $derived(plc.programGraphErrors);
  const visiblePrograms = $derived(
    plc.programs.filter((p) => p.kind === "main" || matches(p.name)),
  );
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
    <Icon name="folder-open" size={14} />
    <span>{t("PLC Programs")}</span>
    <span class="group-spacer"></span>
  </button>
  <button
    type="button"
    class="group-add-fab"
    hidden={!open}
    title={t("New PLC program")}
    aria-label={t("New PLC program")}
    onclick={(e) => {
      e.stopPropagation();
      plc.addProgram();
    }}
  >
    <Icon name="plus" size={13} />
  </button>
  {#if open}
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
            ? t("Main — mandatory entry point")
            : t("{0} — {1} networks", unit.name, unit.program.rungs.length)}
          onclick={() => plc.selectProgram(unit.id)}
          oncontextmenu={(e) => onmenu(e, unit.id)}
        >
          <span class="nav-ico">
            <Icon name={unit.kind === "main" ? "file" : "layers"} size={14} />
          </span>
          <span class="nav-label">{unit.name}</span>
          {#if unit.kind === "main"}
            <span class="nav-meta">{t("ENTRY")}</span>
          {:else if active && plc.programDirty}
            <span class="dirty-dot" title={t("Unsaved edits")}></span>
          {/if}
          {#if invalid}
            <span class="nav-warn" title={graphErrors[0]}><Icon name="warning" size={13} /></span>
          {/if}
        </button>
      {/each}
      {#if visiblePrograms.length === 0}
        <p class="nav-empty">{t("No programs match “{0}”.", search)}</p>
      {/if}
    </div>
  {/if}
</div>
