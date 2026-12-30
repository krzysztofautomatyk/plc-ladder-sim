<script lang="ts">
  /** Menu at a point of the window. Arrows walk, Enter runs, Escape closes. */
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { inside, walk, type MenuItem, type MenuRequest } from "./menu";

  let {
    x,
    y,
    label,
    sections,
    onClose,
    onSide,
    keep = "",
  }: MenuRequest & {
    onClose: () => void;
    /** Left and right arrow; the menu bar goes to its neighbour. */
    onSide?: (step: -1 | 1) => void;
    /** A press on these elements does not close the menu; they close it themselves. */
    keep?: string;
  } = $props();

  let root = $state<HTMLDivElement>();
  let size = $state({ width: 0, height: 0 });
  let before: HTMLElement | null = null;
  const at = $derived({
    x: size.width ? inside(x, size.width, window.innerWidth) : x,
    y: size.height ? inside(y, size.height, window.innerHeight) : y,
  });

  onMount(() => {
    before = document.activeElement as HTMLElement | null;
    const box = root!.getBoundingClientRect();
    size = { width: box.width, height: box.height };
    root!.focus({ preventScroll: true });
  });

  function close() {
    onClose();
    if (before?.isConnected) before.focus({ preventScroll: true });
  }

  function choose(item: MenuItem) {
    close();
    void item.run();
  }

  function onKey(e: KeyboardEvent) {
    e.stopPropagation();
    const items = [...root!.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
    const next = walk(e.key, items.indexOf(document.activeElement as HTMLButtonElement), items.length);
    if (next !== null) {
      e.preventDefault();
      items[next]?.focus();
    } else if (onSide && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      onSide(e.key === "ArrowLeft" ? -1 : 1);
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      close();
    }
  }
</script>

<svelte:window
  onpointerdowncapture={(e) => {
    const target = e.target as Element | null;
    if (!root?.contains(target) && !(keep && target?.closest?.(keep))) onClose();
  }}
  onblur={onClose}
  onresize={onClose}
/>

<div
  class="app-menu-drop menu"
  role="menu"
  aria-label={label}
  tabindex="-1"
  bind:this={root}
  style="left:{at.x}px; top:{at.y}px"
  onkeydown={onKey}
  oncontextmenu={(e) => e.preventDefault()}
>
  {#each sections.filter((s) => s.items.length) as section, i (i)}
    {#if i > 0}<div class="menu-sep"></div>{/if}
    {#if section.title}<div class="menu-title">{section.title}</div>{/if}
    <!-- One of several is a choice, a mark on its own a switch. -->
    {@const choice = section.items.filter((one) => one.checked !== undefined).length > 1}
    {#each section.items as item, n (n)}
      <button
        type="button"
        role={item.checked === undefined ? "menuitem" : choice ? "menuitemradio" : "menuitemcheckbox"}
        aria-checked={item.checked}
        class:danger={item.danger}
        disabled={item.disabled}
        title={item.title}
        onclick={() => choose(item)}
      >
        {#if item.icon}<Icon name={item.icon} size={16} />{/if}
        {item.label}
        {#if item.checked}<span class="check-mark"><Icon name="check" size={16} /></span>{/if}
        {#if item.keys}<span class="shortcut">{item.keys}</span>{/if}
      </button>
    {/each}
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    /* Also above a dialog that has opened it. */
    z-index: 1250;
    min-width: 230px;
    max-height: calc(100vh - 12px);
    overflow: auto;
    box-sizing: border-box;
    outline: none;
  }
  .menu button:focus-visible {
    background: var(--bg-hover);
    color: var(--text-strong);
    outline: 2px solid var(--cds-focus);
    outline-offset: -2px;
  }
  .menu .danger {
    color: var(--cds-text-error);
  }
  .menu .danger:hover:not(:disabled),
  .menu .danger:focus-visible {
    background: var(--red-solid);
    color: var(--cds-text-on-color);
  }
</style>
