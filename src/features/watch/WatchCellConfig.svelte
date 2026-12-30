<script lang="ts">
  /** Access, write mode and colour of one row, chosen in the edit mode. */
  import { t } from "../../shared/i18n/index.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { WatchColor, WatchColorCondition, WatchItem, WatchWriteMode } from "../../shared/types";
  import { accessOf, rangeOf, writeModeOf } from "./watchCell";

  let {
    tableId,
    sectionId,
    item,
    word,
    writable,
    colors,
    colored,
  }: {
    tableId: string;
    sectionId: string;
    item: WatchItem;
    word: boolean;
    /** A register that may be written: it can have a slider and a range. */
    writable: boolean;
    colors: WatchColor[];
    colored: boolean;
  } = $props();

  const access = $derived(accessOf(item));
  const mode = $derived(writeModeOf(item));
  const range = $derived(rangeOf(item));
  const setRange = (patch: Pick<WatchItem, "slider" | "min" | "max">) => plc.setWatchItemRange(tableId, sectionId, item.id, patch);

  function setAccess(value: string) {
    plc.setWatchItemAccess(tableId, sectionId, item.id, value === "ro" ? "ro" : "rw");
  }

  function setColor(value: string) {
    plc.setWatchItemColor(tableId, sectionId, item.id, value || null);
  }

  function setColorWhen(value: string) {
    const when: WatchColorCondition = value === "always" || value === "off" ? value : "on";
    plc.setWatchItemColorWhen(tableId, sectionId, item.id, when);
  }

  function setWriteMode(value: string) {
    const next: WatchWriteMode = value === "hold1" || value === "hold0" ? value : "toggle";
    plc.setWatchItemWriteMode(tableId, sectionId, item.id, next);
  }
</script>

<div class="wf-config" class:colored>
  <label title={t("Dostęp w tej tabeli: Read only albo Read/write")}>
    <span class="wf-cfg-label">{t("Dostęp")}</span>
    <select
      aria-label={t("Dostęp")}
      value={access}
      onchange={(e) => setAccess(e.currentTarget.value)}
    >
      <option value="ro">{t("Read only")}</option>
      <option value="rw">{t("Read/write")}</option>
    </select>
  </label>
  {#if !word && access === "rw"}
    <label title={t("Bit: przełączanie kliknięciem albo przytrzymanie = 1 / 0")}>
      <span class="wf-cfg-label">{t("Zapis")}</span>
      <select
        aria-label={t("Tryb zapisu bitu")}
        value={mode}
        onchange={(e) => setWriteMode(e.currentTarget.value)}
      >
        <option value="toggle">{t("Przełącz 0/1")}</option>
        <option value="hold1">{t("Przytrzymaj = 1")}</option>
        <option value="hold0">{t("Przytrzymaj = 0")}</option>
      </select>
    </label>
  {/if}
  {#if word && writable && access === "rw"}
    <label title={t("Suwak i przyciski ±1, ±10, ±100 w komórce; wartość idzie do sterownika od razu")}>
      <input type="checkbox" checked={item.slider === true} onchange={(e) => setRange({ slider: e.currentTarget.checked })} />
      <span class="wf-cfg-label">{t("Suwak")}</span>
    </label>
    <label title={t("Najmniejsza wartość, którą można tu wpisać")}>
      <span class="wf-cfg-label">{t("Min")}</span>
      <NumberInput class="wf-range" max={range.max - 1} value={range.min} label={t("Najmniejsza wartość")} onchange={(min) => setRange({ min })} />
    </label>
    <label title={t("Największa wartość, którą można tu wpisać")}>
      <span class="wf-cfg-label">{t("Max")}</span>
      <NumberInput class="wf-range" min={range.min + 1} max={65535} value={range.max} label={t("Największa wartość")} onchange={(max) => setRange({ max })} />
    </label>
  {/if}
  <label title={t("Kolor komórki z palety tej tabeli")}>
    <span class="wf-cfg-label">{t("Kolor")}</span>
    <select
      aria-label={t("Kolor")}
      value={item.colorId ?? ""}
      onchange={(e) => setColor(e.currentTarget.value)}
    >
      <option value="">{t("— brak —")}</option>
      {#each colors as c (c.id)}
        <option value={c.id}>{c.name}</option>
      {/each}
    </select>
  </label>
  {#if item.colorId}
    <label title={t("Kiedy kolor ma być widoczny")}>
      <span class="wf-cfg-label">{t("Kiedy")}</span>
      <select
        aria-label={t("Kiedy kolor")}
        value={item.colorWhen ?? "on"}
        onchange={(e) =>
          setColorWhen(e.currentTarget.value)}
      >
        <option value="on">{t("gdy 1 / ≠0")}</option>
        <option value="off">{t("gdy 0")}</option>
        <option value="always">{t("zawsze")}</option>
      </select>
    </label>
  {/if}
</div>

<style>
  .wf-config {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
    margin-top: 1px;
    min-width: 0;
  }
  .wf-config label {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 3px;
    min-width: 0;
    max-width: 100%;
  }
  .wf-cfg-label {
    font-size: 12px;
    color: var(--tia-muted);
  }
  .wf-config :global(.wf-range) {
    width: 58px;
    padding: 1px 4px;
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .wf-config select {
    font-size: 14px;
    padding: 1px 2px;
    min-width: 0;
    max-width: min(110px, 100%);
    border-color: var(--tia-border-light);
    background: var(--bg-card-2);
    color: var(--tia-text);
  }
  .wf-config select:focus {
    background: var(--bg-card);
  }
  .wf-config.colored .wf-cfg-label {
    color: inherit;
  }
  .wf-config.colored select {
    color: var(--text);
    background: var(--bg-card);
  }
</style>
