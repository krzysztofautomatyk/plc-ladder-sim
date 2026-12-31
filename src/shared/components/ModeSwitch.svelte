<script lang="ts" module>
  export type ProgramMode = "edit" | "simulation";
</script>

<script lang="ts">
  /** Writing the program, or working its variables: the same switch for both kinds of PLC. */
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { mode, setMode, short = false }: { mode: ProgramMode; setMode: (mode: ProgramMode) => void; /** Only the icons. */ short?: boolean } = $props();
  const MODES = $derived([
    { id: "edit", icon: "edit", name: t("Edycja"), title: t("Edycja programu") },
    { id: "simulation", icon: "play", name: t("Symulacja"), title: t("Symulacja: program tylko do odczytu, a kliknięcie zmienia wartość zmiennej") },
  ] as const);
</script>

<div class="mode-switch" role="group" aria-label={t("Tryb programu")}>
  {#each MODES as m (m.id)}
    <button type="button" class:active={mode === m.id} aria-pressed={mode === m.id} aria-label={m.name} title={m.title} onclick={() => setMode(m.id)}><Icon name={m.icon} size={12} />{#if !short}<span>{m.name}</span>{/if}</button>
  {/each}
</div>

<style>
  .mode-switch {
    display: inline-flex;
    align-items: center;
    height: 26px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    overflow: hidden;
    flex-shrink: 0;
  }
  .mode-switch button {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    border: none;
    background: transparent;
    color: var(--text-muted);
    height: 100%;
    padding: 0 9px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .mode-switch button + button {
    border-left: 1px solid var(--border-subtle);
  }
  .mode-switch button:hover {
    color: var(--text-strong);
    background: var(--bg-hover);
  }
  .mode-switch button.active {
    background: var(--cds-layer-selected-inverse);
    color: var(--cds-text-inverse);
  }
</style>
