<script lang="ts" module>
  export interface MenuItem {
    label: string;
    run: () => void;
    keys?: string;
    disabled?: boolean;
    danger?: boolean;
    /** One of a few choices; the current one has a mark. */
    checked?: boolean;
  }
  export interface MenuSection {
    title?: string;
    items: MenuItem[];
  }
  export interface MenuRequest {
    x: number;
    y: number;
    label: string;
    sections: MenuSection[];
  }
</script>

<script lang="ts">
  /** Menu at a point of the window. Arrows walk, Enter runs, Escape closes. */
  import { onMount } from "svelte";

  let { x, y, label, sections, onClose }: MenuRequest & { onClose: () => void } = $props();

  let root = $state<HTMLDivElement>();
  // svelte-ignore state_referenced_locally (moved once the size is known)
  let at = $state({ x, y });
  let before: HTMLElement | null = null;

  onMount(() => {
    before = document.activeElement as HTMLElement | null;
    const box = root!.getBoundingClientRect();
    at = {
      x: Math.max(6, Math.min(x, window.innerWidth - box.width - 6)),
      y: Math.max(6, Math.min(y, window.innerHeight - box.height - 6)),
    };
    root!.focus({ preventScroll: true });
  });

  function close() {
    onClose();
    if (before?.isConnected) before.focus({ preventScroll: true });
  }

  function choose(item: MenuItem) {
    close();
    item.run();
  }

  function onKey(e: KeyboardEvent) {
    e.stopPropagation();
    const items = [...root!.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    const go: Record<string, number> = {
      ArrowDown: i + 1,
      ArrowUp: i < 0 ? items.length - 1 : i - 1,
      Home: 0,
      End: items.length - 1,
    };
    if (e.key in go) {
      e.preventDefault();
      items[(go[e.key]! + items.length) % items.length]?.focus();
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      close();
    }
  }
</script>

<svelte:window
  onpointerdowncapture={(e) => {
    if (!root?.contains(e.target as Node)) onClose();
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
    {#each section.items as item (item.label)}
      <button
        type="button"
        role={item.checked === undefined ? "menuitem" : "menuitemradio"}
        aria-checked={item.checked}
        class:danger={item.danger}
        disabled={item.disabled}
        onclick={() => choose(item)}
      >
        {item.label}
        {#if item.checked}<span class="check-mark">✓</span>{/if}
        {#if item.keys}<span class="shortcut">{item.keys}</span>{/if}
      </button>
    {/each}
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    min-width: 230px;
    max-height: calc(100vh - 12px);
    overflow: auto;
    box-sizing: border-box;
    outline: none;
  }
  .menu button {
    padding-block: 5px;
  }
  .menu button:focus-visible {
    background: var(--accent);
    color: #fff;
    outline: none;
  }
  .menu button:focus-visible .shortcut,
  .menu button:focus-visible .check-mark {
    color: #fff;
  }
  .danger {
    color: var(--red-text);
  }
</style>
