<script lang="ts">
  /** The bar above the networks: program, mode, version and zoom. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { ladder } from "../lib/ladderEditing.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { onlyAllowed } from "../../../shared/lib/onlyAllowed";
  import { VERSION_RULE } from "../../../shared/lib/typingRules";

  let {
    mode,
    setMode,
    zoomPct = $bindable(),
    oncalls,
  }: {
    mode: "edit" | "simulation";
    setMode: (mode: "edit" | "simulation") => void;
    zoomPct: number;
    oncalls: () => void;
  } = $props();

  /** Comes back when the version is left empty. */
  let versionBefore = "1.0.0";

  const issueText = $derived(
    ladder.issues.length
      ? t("Błędy w programie: {0}. Kliknij, aby przejść do następnego.", ladder.issues.length)
      : "",
  );

  function zoomBy(delta: number) {
    zoomPct = Math.max(50, Math.min(200, zoomPct + delta));
  }
</script>

<div class="editor-toolbar">
  <div class="block-title">
    <span class="prog-ico"><Icon name="layers" size={14} /></span>
    <span class="prog-name">{plc.program.name}</span>
    <span class="lang">LAD</span>
    <span class="hint">{t("Sieci: {0}", plc.program.rungs.length)}</span>
  </div>
  <!-- Buttons that come and go stay left, so that the rest does not move. -->
  {#if issueText}
    <button
      type="button"
      class="tia-btn issues"
      title={issueText}
      aria-label={issueText}
      onclick={() => ladder.showNextIssue()}
    >
      <Icon name="warning" size={14} /> {t("Błędy: {0}", ladder.issues.length)}
    </button>
  {/if}
  {#if plc.forces.length > 0}
    <button
      type="button"
      class="tia-btn force-release"
      title={t("Zwolnij wszystkie aktywne wymuszenia procesowe")}
      onclick={() => void plc.releaseAllForces()}
      >{t("⏏ Zwolnij wymuszenia ({0})", plc.forces.length)}</button
    >
  {/if}
  <div class="mode-switch" role="group" aria-label={t("Tryb programu")}>
    <button
      type="button"
      class:active={mode === "edit"}
      aria-pressed={mode === "edit"}
      title={t("Edycja programu")}
      onclick={() => setMode("edit")}>{t("✎ Edycja")}</button
    >
    <button
      type="button"
      class:active={mode === "simulation"}
      aria-pressed={mode === "simulation"}
      title={t("Symulacja: program tylko do odczytu; klikaj cewki, bity i bloki, aby wymuszać wartości")}
      onclick={() => setMode("simulation")}>{t("▶ Symulacja")}</button
    >
  </div>
  <label class="ver-wrap" title={t("Wersja programu")}>
    <span>v</span>
    <input
      class="ver"
      bind:value={plc.program.version}
      use:onlyAllowed={VERSION_RULE}
      onfocus={(e) => (versionBefore = e.currentTarget.value)}
      onblur={() => (plc.program.version = plc.program.version.replace(/\.+$/, "") || versionBefore)}
      aria-label={t("Wersja programu")}
      disabled={mode === "simulation"}
    />
  </label>
  <div class="zoom-ctl" role="group" aria-label={t("Powiększenie")}>
    <button type="button" class="zoom-btn" title={t("Pomniejsz")} aria-label={t("Pomniejsz")} disabled={zoomPct <= 50} onclick={() => zoomBy(-10)}>−</button>
    <button type="button" class="zoom-val" title={t("Powiększenie 100%")} aria-label={t("Powiększenie 100%")} onclick={() => (zoomPct = 100)}>{zoomPct}%</button>
    <button type="button" class="zoom-btn" title={t("Powiększ")} aria-label={t("Powiększ")} disabled={zoomPct >= 200} onclick={() => zoomBy(10)}>+</button>
  </div>
  <button
    type="button"
    class="tia-btn"
    class:tia-btn-primary={!!ladder.why}
    title={t("Pokazuje, co blokuje zaznaczoną cewkę lub inny element (klawisz ?)")}
    aria-pressed={!!ladder.why}
    onclick={() => (ladder.why ? ladder.closeWhy() : ladder.askWhy())}
  >
    <Icon name="help" size={14} /> {t("Dlaczego?")}
  </button>
  <button type="button" class="tia-btn" onclick={() => oncalls()} title={t("Programy wywoływane przez ten program")}>
    <Icon name="layers" size={14} /> {t("Wywołania{0}", plc.activeProgram.calls.length ? ` (${plc.activeProgram.calls.length})` : "")}
  </button>
</div>

<style>
  .editor-toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    z-index: 5;
    flex-wrap: wrap;
  }
  .block-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    min-width: 0;
    margin-right: auto;
  }
  .prog-ico {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--accent-text);
    flex-shrink: 0;
  }
  .prog-name {
    font-weight: 700;
    color: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lang {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.04em;
    color: var(--accent-text);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    background: var(--accent-soft);
    padding: 1px 5px;
    border-radius: 4px;
    flex-shrink: 0;
  }
  .ver-wrap {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 10px;
    color: var(--text-faint);
    flex-shrink: 0;
  }
  .ver {
    width: 58px;
    min-height: 26px;
    padding: 2px 5px;
    font-family: var(--font-mono);
    font-size: 10.5px;
    text-align: center;
  }
  .hint {
    font-size: 10.5px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .mode-switch {
    display: inline-flex;
    align-items: center;
    height: 26px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    overflow: hidden;
    flex-shrink: 0;
  }
  .mode-switch button {
    border: none;
    background: transparent;
    color: var(--text-muted);
    height: 100%;
    padding: 0 9px;
    font-size: 11px;
    font-weight: 700;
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
    background: var(--accent);
    color: var(--accent-contrast);
  }
  .mode-switch button.active:hover {
    background: var(--accent-hover);
    color: var(--accent-contrast);
  }
  .issues {
    color: var(--red-text);
    border-color: var(--red);
    background: var(--red-soft);
    white-space: nowrap;
  }
  .force-release {
    color: var(--amber-text);
    border-color: var(--amber);
    background: var(--amber-soft);
    white-space: nowrap;
  }
  .zoom-ctl {
    display: inline-flex;
    align-items: center;
    height: 26px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    overflow: hidden;
    flex-shrink: 0;
  }
  .zoom-btn,
  .zoom-val {
    border: none;
    background: transparent;
    color: var(--text);
    height: 100%;
    padding: 0 7px;
    font-size: 11px;
    font-family: var(--font-mono);
    font-weight: 600;
  }
  .zoom-btn:hover:not(:disabled),
  .zoom-val:hover {
    background: var(--bg-hover);
    color: var(--accent-text);
  }
  .zoom-val {
    min-width: 42px;
    border-left: 1px solid var(--border-subtle);
    border-right: 1px solid var(--border-subtle);
    color: var(--text-muted);
  }
</style>
