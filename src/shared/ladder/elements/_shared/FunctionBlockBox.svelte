<script lang="ts">
  /**
   * Function-block glyph for timers, counters, math, move and compare —
   * compact instruction box with parameter rows and live process values.
   */
  import { t } from "../../../i18n/index.svelte";
  import { useCell } from "./cellContext";

  interface Row {
    k: string;
    /** Address label (e.g. R100) or full "R100=350" if value omitted. */
    v: string;
    /** Live numeric/string value shown large on the right (TIA online). */
    val?: string;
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
            <span class="val live" title={t("Bieżąca wartość")}>{r.val}</span>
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
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 40%, transparent);
  }
  .fb {
    min-width: 136px;
    box-sizing: border-box;
    border: 1.5px solid var(--border-strong);
    background: var(--bg-card);
    border-radius: 6px;
    box-shadow: var(--shadow-sm);
  }
  .fb-wrap.hot .fb,
  .fb-wrap.online .fb {
    border-color: var(--wire-hot);
    box-shadow: 0 0 6px color-mix(in srgb, var(--wire-hot) 35%, transparent);
  }
  .fb-h {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 18px;
    box-sizing: border-box;
    padding: 0 6px;
    border-radius: 4px 4px 0 0;
    background: linear-gradient(180deg, #2563eb, #1d4ed8);
    color: #fff;
  }
  .fb-h .mn {
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.06em;
  }
  /* The instance number has to be readable in every state of the block. */
  .fb-h .sub {
    padding: 0 4px;
    border-radius: 3px;
    background: rgba(0, 0, 0, 0.28);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 800;
    line-height: 14px;
    color: #fff;
  }
  .live-dot {
    font-size: 8px;
    color: #86efac;
    margin-left: 2px;
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.35;
    }
  }
  .fb-wrap.hot .fb-h,
  .fb-wrap.online .fb-h {
    background: linear-gradient(180deg, #15803d, #166534);
  }
  /*
   * One grid for all rows: name, address, value. Every value box fills the last
   * column, so the boxes of a block share both edges. The column has room for
   * 65535 and does not move while the values change.
   */
  .fb-b {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) minmax(48px, auto);
    grid-auto-rows: 17px;
    align-items: center;
    column-gap: 6px;
    padding: 3px 7px;
    font-family: var(--font-mono);
    font-size: 9.5px;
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
    font-weight: 700;
    white-space: nowrap;
  }
  .val {
    grid-column: 3;
    height: 15px;
    box-sizing: border-box;
    border: 1px solid var(--border);
    border-radius: 3px;
    padding: 0 4px;
    font-size: 10.5px;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
    line-height: 13px;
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
    border-radius: 3px;
    background: transparent;
    font: inherit;
    font-weight: 700;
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
    font-weight: 800;
    line-height: 13px;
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
    border-color: #fff;
    background: rgba(255, 255, 255, 0.18);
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
