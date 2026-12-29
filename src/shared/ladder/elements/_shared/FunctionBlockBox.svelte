<script lang="ts">
  /**
   * Function-block glyph for timers, counters, math, move and compare —
   * compact instruction box with parameter rows and live process values.
   */
  import { t } from "../../../i18n/index.svelte";
  import FormatText from "../../../components/FormatText.svelte";
  import { formats } from "../../../stores/formats.svelte";
  import type { Address, NumType } from "../../../types";
  import { useCell } from "./cellContext";

  interface Row {
    k: string;
    /** Address label (e.g. R100) or full "R100=350" if value omitted. */
    v: string;
    /** Live numeric/string value shown large on the right (TIA online). */
    val?: string;
    /** Where the value is and its type: a click on it chooses the format. */
    at?: Address;
    type?: NumType;
    /** Highlight live process-image values during RUN. */
    live?: boolean;
    /** Name of the value in `elementFields`, when it can be typed here. */
    field?: string;
  }
  interface Props {
    title: string;
    subtitle?: string;
    /** As `field` of a row, for the instance number in the header. */
    subtitleField?: string;
    rows: Row[];
    hot?: boolean;
    /** When true, show online styling even if not power-flow hot. */
    online?: boolean;
  }
  let { title, subtitle = "", subtitleField, rows, hot = false, online = false }: Props = $props();

  const cell = useCell();

  function edit(e: MouseEvent, field: string) {
    e.stopPropagation();
    cell?.start(field);
  }
</script>

{#snippet value(text: string, field: string | undefined)}
  {#if cell && field && cell.field === field}
    <cell.input element={cell.element} {field} />
  {:else if cell?.editable && field}
    <button type="button" class="addr" tabindex="-1" title={t("Kliknij, aby zmienić")} onclick={(e) => edit(e, field)}
      >{text}</button
    >
  {:else}
    <span class="addr">{text}</span>
  {/if}
{/snippet}

<div class="fb-wrap" class:hot class:online>
  <i class="stub" class:hot={cell?.powerIn}></i>
  <div class="fb">
    <div class="fb-h">
      <span class="mn">{title}</span>
      {#if subtitle}<span class="sub">{@render value(subtitle, subtitleField)}</span>{/if}
      {#if online}<span class="live-dot" title={t("Wartości na żywo")}>●</span>{/if}
    </div>
    <div class="fb-b">
      {#each rows as r (r.k)}
        <div class="fb-row" class:live={r.live}>
          <span class="k">{r.k}</span>
          {#if r.val != null && r.val !== ""}
            <span class="mid">{@render value(r.v, r.field)}</span>
            <span class="val live" title={t("Bieżąca wartość")}>{#if r.type && r.at && r.at.area !== "constant"}<FormatText value={r.val} type={r.type} name={formats.place(r.at)} label={r.v} />{:else}{r.val}{/if}</span>
          {:else}
            <span class="val">{@render value(r.v, r.field)}</span>
          {/if}
        </div>
      {/each}
    </div>
  </div>
  <i class="stub" class:hot={cell?.powerOut}></i>
</div>

<style>
  /* The wire enters at the first row, 30px below the top edge of the box. */
  .fb-wrap {
    display: flex;
    align-items: flex-start;
  }
  .stub {
    width: 12px;
    height: 2px;
    margin-top: 29px;
    background: var(--wire);
    flex-shrink: 0;
  }
  .stub.hot {
    height: 4px;
    margin-top: 28px;
    background: var(--wire-hot);
  }
  .fb {
    min-width: 152px;
    box-sizing: border-box;
    border: 1.5px solid var(--border-strong);
    background: var(--bg-card);
  }
  .fb-wrap.hot .fb,
  .fb-wrap.online .fb {
    border-color: var(--wire-hot);
  }
  .fb-h {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 20px;
    box-sizing: border-box;
    padding: 0 6px;
    background: var(--accent);
    color: var(--cds-text-on-color);
  }
  .fb-h .mn {
    font-family: var(--font-ui);
    font-size: 12px;
    font-weight: 600;
  }
  /* The instance number has to be readable in every state of the block. */
  .fb-h .sub {
    padding: 0 4px;
    background: color-mix(in srgb, black 28%, transparent);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
    line-height: 14px;
    color: var(--cds-text-on-color);
  }
  .live-dot {
    font-size: 12px;
    color: var(--cds-text-on-color);
    margin-left: 2px;
  }
  .fb-wrap.hot .fb-h,
  .fb-wrap.online .fb-h {
    background: var(--green-solid);
  }
  /*
   * One grid for all rows: name, address, value. Every value box fills the last
   * column, so the boxes of a block share both edges. The column has room for
   * 65535 and does not move while the values change.
   */
  .fb-b {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) minmax(56px, auto);
    grid-auto-rows: 20px;
    align-items: center;
    column-gap: 6px;
    padding: 3px 7px;
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .fb-row {
    display: contents;
  }
  .fb-row .k {
    grid-column: 1;
    color: var(--text-muted);
    font-weight: 600;
  }
  .mid {
    grid-column: 2;
    justify-self: end;
    min-width: max-content;
  }
  .addr {
    color: var(--text-strong);
    font-weight: 600;
    white-space: nowrap;
  }
  .val {
    grid-column: 3;
    height: 18px;
    box-sizing: border-box;
    border: 1px solid var(--border);
    padding: 0 4px;
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    line-height: 16px;
    text-align: right;
    white-space: nowrap;
  }
  .val.live {
    color: var(--accent-text);
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
  }
  button.addr {
    border: 1px solid transparent;
    background: transparent;
    font: inherit;
    font-weight: 600;
    line-height: 1.2;
    padding: 0 3px;
    cursor: text;
  }
  button.addr:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  /* The whole box takes the click. */
  .val:has(> button) {
    padding: 0;
  }
  .val > button.addr {
    display: block;
    width: 100%;
    height: 100%;
    border: 0;
    padding: 0 4px;
    font-weight: 600;
    line-height: 16px;
    text-align: right;
  }
  .val:has(> button:hover) {
    border-color: var(--accent);
  }
  /* The typed text is wider than the box and grows to the left. */
  .val:has(> :global(.inline-value)) {
    height: auto;
    border: 0;
    padding: 0;
    margin-left: -30px;
  }
  .sub .addr {
    color: inherit;
  }
  .sub button.addr:hover {
    border-color: var(--cds-text-on-color);
    background: color-mix(in srgb, white 18%, transparent);
  }
  .fb-row.live .addr {
    color: var(--accent-text);
  }
  .fb-wrap.hot .fb-row.live .addr,
  .fb-wrap.online .fb-row.live .addr {
    color: var(--green-text);
  }
  .fb-wrap.hot .val.live,
  .fb-wrap.online .val.live {
    color: var(--green-text);
    background: var(--green-soft);
    border-color: color-mix(in srgb, var(--green) 45%, transparent);
  }
</style>
