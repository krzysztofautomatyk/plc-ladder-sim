<script lang="ts">
  /** The quick icons, the menu, and the name and the state of the open project. A menu opens under its own button. */
  import { updates } from "../../features/updates/updates.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { roving } from "../../shared/lib/roving";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { MENUS } from "./menus";
  import QuickAccess from "./QuickAccess.svelte";
  import { shell } from "./shell.svelte";

  const GAP = 1;
  const buttons: HTMLButtonElement[] = $state([]);
  const at = $derived(MENUS().findIndex((m) => m.id === shell.menu));
  const place = $derived.by(() => {
    const box = buttons[at]?.getBoundingClientRect();
    return box ? { x: box.left, y: box.bottom + GAP } : null;
  });

  function toSide(step: -1 | 1) {
    const next = (at + step + MENUS().length) % MENUS().length;
    buttons[next]?.focus({ preventScroll: true });
    shell.menu = MENUS()[next]!.id;
  }

  /** The arrows are in `roving`. A letter goes to the next menu that begins with it. */
  function onKey(e: KeyboardEvent, index: number) {
    const all = MENUS();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      shell.menu = all[index]!.id;
    } else if (e.key.length === 1 && e.key !== " " && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const begins = (i: number) => t(all[i % all.length]!.label).toLowerCase().startsWith(e.key.toLowerCase());
      const step = all.findIndex((_, i) => begins(index + 1 + i));
      if (step < 0) return;
      e.preventDefault();
      e.stopPropagation();
      buttons[(index + 1 + step) % all.length]?.focus();
    }
  }
</script>

<header class="app-menubar">
  <QuickAccess />

  <div class="app-menu-root" role="menubar" aria-label={t("Menu główne")} use:roving>
    {#each MENUS() as menu, i (menu.id)}
      <button
        type="button"
        role="menuitem"
        class="app-menu-btn"
        class:open={shell.menu === menu.id}
        aria-haspopup="menu"
        aria-expanded={shell.menu === menu.id}
        bind:this={buttons[i]}
        onclick={() => (shell.menu = shell.menu === menu.id ? null : menu.id)}
        onpointerenter={() => {
          if (shell.menu) shell.menu = menu.id;
        }}
        onkeydown={(e) => onKey(e, i)}>{t(menu.label)}</button
      >
    {/each}
  </div>
  {#if place && MENUS()[at]}
    {#key at}
      <ContextMenu
        {...place}
        label={t(MENUS()[at].label)}
        sections={MENUS()[at].sections()}
        keep=".app-menu-btn"
        onSide={toSide}
        onClose={() => (shell.menu = null)}
      />
    {/key}
  {/if}

  <div class="menubar-spacer"></div>

  <div class="menubar-context">
    {#if updates.announced}
      <button type="button" class="menubar-chip update-chip" onclick={() => updates.show()}>
        <Icon name="download" size={12} /> {t("Aktualizacja {0}", updates.announced)}
      </button>
    {/if}
    {#if shell.hasProject}
      <strong title={plc.projectName}>{plc.projectName}</strong>
      {#if plc.programGraphErrors.length > 0}
        <span class="menubar-chip" class:broken={true} title={plc.programGraphErrors[0]}>
          <Icon name="warning" size={12} /> {t("Call graph")}<span class="sr-only">: {plc.programGraphErrors.join("; ")}</span>
        </span>
      {/if}
      <span class="menubar-chip" class:saved={!shell.dirty} class:dirty={shell.dirty}>
        <span class="status-dot" class:amber={shell.dirty} class:green={!shell.dirty}></span>
        {shell.dirty ? t("Unsaved") : t("Saved")}
      </span>
    {/if}
  </div>
</header>

<style>
  .update-chip {
    cursor: pointer;
    color: var(--accent-text);
    border-color: var(--accent);
  }
  .broken {
    color: var(--red-text);
    border-color: var(--red);
  }
</style>
