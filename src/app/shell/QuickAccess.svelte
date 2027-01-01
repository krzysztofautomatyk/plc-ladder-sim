<script lang="ts">
  /** The icons before the menu, as the quick access of Office. A tooltip gives the name, the state and the shortcut. */
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { inside } from "../../shared/components/menu";
  import { roving } from "../../shared/lib/roving";
  import { t } from "../../shared/i18n/index.svelte";
  import type { CommandId } from "../../shared/lib/keymap";
  import { keymap } from "../../shared/stores/keymap.svelte";
  import { command, QUICK } from "./commands";
  import { importExport } from "./menus";
  import { shell } from "./shell.svelte";

  const WAIT_MS = 250;
  /** Time for the pointer to go from the icon to its tooltip. */
  const STAY_MS = 120;
  const uid = $props.id();
  const places: Partial<Record<CommandId, HTMLElement>> = $state({});
  let pointed = $state<CommandId | null>(null);
  let width = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;

  const told = $derived(pointed && command(pointed));
  const under = (id: CommandId, gap: number) => {
    const box = places[id]!.getBoundingClientRect();
    return { x: box.left, y: box.bottom + gap };
  };

  function point(id: CommandId, wait = WAIT_MS) {
    clearTimeout(timer);
    // From one icon to the next it follows at once.
    if (pointed) pointed = id;
    else timer = setTimeout(() => (pointed = id), wait);
  }
  function leave() {
    clearTimeout(timer);
    pointed = null;
  }
  function away() {
    clearTimeout(timer);
    timer = setTimeout(leave, STAY_MS);
  }
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || !pointed) return;
    e.stopPropagation();
    leave();
  }
  $effect(() => () => clearTimeout(timer));
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="quick" role="toolbar" aria-label={t("Main toolbar")} tabindex="-1" onpointerleave={away} use:roving>
  {#each QUICK as group, i (i)}
    {#if i > 0}<span class="quick-sep"></span>{/if}
    {#each group as id (id)}
      {@const one = command(id)}
      <!-- A button that is off stays in the row: RUN does not lose the focus when the PLC starts, and its name can be read. -->
      <span class="place" role="presentation" bind:this={places[id]} onpointerenter={() => point(id)}>
        <button
          type="button"
          class={["quick-btn", one.tone, { active: one.active }]}
          data-command={id}
          aria-label={one.name}
          aria-describedby={pointed === id ? `${uid}-tip` : undefined}
          aria-pressed={one.lamp ? one.lamp !== "off" : undefined}
          aria-haspopup={id === "transfer" ? "menu" : undefined}
          aria-expanded={id === "transfer" ? shell.transferOpen : undefined}
          aria-disabled={one.disabled || undefined}
          onclick={() => {
            if (one.disabled) return;
            leave();
            shell.menu = null;
            void one.run();
          }}
          onfocus={(e) => {
            if (e.currentTarget.matches(":focus-visible")) point(id, 0);
          }}
          onblur={leave}
        >
          <Icon name={one.icon} size={16} />
          {#if one.lamp}<span class="lamp {one.lamp}"></span>{/if}
        </button>
      </span>
    {/each}
  {/each}
</div>

{#if pointed && told && !shell.transferOpen}
  {@const at = under(pointed, 4)}
  {@const keys = keymap.hint(pointed)}
  <div class="tip" id="{uid}-tip" role="tooltip" onpointerenter={() => clearTimeout(timer)} onpointerleave={away} bind:clientWidth={width} style="left:{inside(at.x, width, window.innerWidth)}px; top:{at.y}px">
    <span>{told.name}</span>
    {#if keys}<kbd>{keys}</kbd>{/if}
    {#if told.state}<small>{told.state}</small>{/if}
    {#if told.disabled && told.why}<small>{told.why}</small>{/if}
  </div>
{/if}

{#if shell.transferOpen && places.transfer}
  <ContextMenu
    {...under("transfer", 1)}
    label={t("Import / Export")}
    sections={importExport()}
    keep="[data-command=transfer]"
    onClose={() => (shell.transferOpen = false)}
  />
{/if}

<style>
  .quick,
  .place {
    display: flex;
    align-items: stretch;
    flex-shrink: 0;
  }
  .quick {
    padding: 0 8px 0 4px;
    margin-right: 8px;
    border-right: 1px solid var(--header-line);
  }
  .quick-sep {
    width: 1px;
    height: 16px;
    margin: 0 4px;
    align-self: center;
    background: var(--header-line);
  }
  .quick-btn {
    position: relative;
    display: grid;
    place-items: center;
    width: 30px;
    border: 0;
    background: transparent;
    color: var(--header-text);
  }
  .quick-btn:hover {
    background: var(--header-hover);
  }
  .quick-btn.active {
    background: var(--header-active);
    box-shadow: inset 0 -2px var(--header-text);
  }
  .quick-btn.run {
    color: var(--header-run);
  }
  .quick-btn.stop {
    color: var(--header-stop);
  }
  .quick-btn[aria-disabled] {
    background: transparent;
    color: var(--header-off);
    cursor: default;
  }
  .lamp {
    position: absolute;
    right: 3px;
    bottom: 8px;
    width: 8px;
    height: 8px;
    /* Off is an empty ring, so it can be told from on without the colour. */
    border: 1px solid var(--header-text);
    border-radius: 50%;
    background: var(--header);
    forced-color-adjust: none;
  }
  .lamp.on {
    border-color: var(--header);
    background: var(--header-run);
  }
  .lamp.warn {
    border-color: var(--header);
    background: var(--amber);
  }
  .tip {
    position: fixed;
    z-index: 1100;
    display: grid;
    grid-template-columns: auto auto;
    justify-content: start;
    align-items: center;
    gap: 4px 12px;
    width: max-content;
    max-width: 320px;
    padding: 6px 12px;
    border: 1px solid var(--border-strong);
    background: var(--bg-card);
    color: var(--text);
    box-shadow: var(--shadow-lg);
    font-size: 14px;
    line-height: 1.3;
  }
  .tip kbd {
    padding: 1px 6px;
    border: 1px solid currentColor;
    background: none;
    color: inherit;
    font-family: inherit;
    font-size: 14px;
    white-space: nowrap;
  }
  .tip small {
    grid-column: 1 / -1;
    font-size: 12px;
  }
  @media (max-width: 1240px) {
    .quick-btn {
      width: 26px;
    }
    .quick-sep {
      margin: 0 2px;
    }
  }
</style>
