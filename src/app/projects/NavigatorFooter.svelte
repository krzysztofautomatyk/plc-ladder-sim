<script lang="ts">
  /** Settings of the workspace, a refresh and the button that hides the navigator. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { shell } from "../shell/shell.svelte";

  let { onhide }: { onhide: () => void } = $props();

  let settingsOpen = $state(false);
  let root = $state<HTMLElement | null>(null);
</script>

<svelte:window
  onpointerdown={(e) => {
    if (settingsOpen && !root?.contains(e.target as Node | null)) settingsOpen = false;
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") settingsOpen = false;
  }}
/>

<div class="nav-footer" bind:this={root}>
  <button
    type="button"
    class="icon-btn"
    class:active={settingsOpen}
    title={t("Workspace settings (theme, Auto Save)")}
    aria-label={t("Workspace settings")}
    onclick={() => (settingsOpen = !settingsOpen)}
  >
    <Icon name="settings" size={16} />
  </button>
  <button
    type="button"
    class="icon-btn"
    title={t("Refresh live forces and tags")}
    aria-label={t("Refresh live forces and tags")}
    onclick={() => {
      void plc.refreshSymbols();
      plc.message = t("Refreshed live state");
    }}
  >
    <Icon name="refresh" size={16} />
  </button>
  <span class="nav-footer-spacer"></span>
  <button
    type="button"
    class="icon-btn"
    title={t("Hide Project Navigator")}
    aria-label={t("Hide Project Navigator")}
    onclick={onhide}
  >
    <Icon name="sidebar" size={16} />
  </button>

  {#if settingsOpen}
    <div class="ctx-menu settings-menu" role="menu" aria-label={t("Workspace settings")}>
      <div class="menu-title">{t("Theme")}</div>
      {#each ["system", "light", "dark"] as const as mode}
        <button
          type="button"
          role="menuitemradio"
          aria-checked={plc.theme === mode}
          onclick={() => plc.setTheme(mode)}
        >
          <Icon name={mode === "system" ? "monitor" : mode === "light" ? "sun" : "moon"} size={16} />
          <span>{mode === "system" ? t("System theme") : mode === "light" ? t("Light theme") : t("Dark theme")}</span>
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
        <Icon name="save" size={16} />
        <span>{t("Auto Save")}</span>
        {#if plc.autoSaveEnabled}<span class="check-mark">✓</span>{/if}
      </button>
      <div class="menu-sep"></div>
      <button type="button" role="menuitem" onclick={() => { settingsOpen = false; shell.settingsOpen = true; }}>
        <Icon name="settings" size={16} />
        <span>{t("Ustawienia aplikacji…")}</span>
      </button>
      <button
        type="button"
        role="menuitem"
        onclick={() => {
          settingsOpen = false;
          shell.shortcutsOpen = true;
        }}
      >
        <Icon name="keyboard" size={16} />
        <span>{t("Skróty klawiszowe…")}</span>
      </button>
    </div>
  {/if}
</div>

<style>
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
