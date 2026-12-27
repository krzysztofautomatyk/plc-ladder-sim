<script lang="ts">
  /**
   * Function-block glyph for timers, counters, math, move and compare —
   * compact instruction box with parameter rows and live process values.
   */
  import InlineValue from "./InlineValue.svelte";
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
    <InlineValue element={cell.element} {field} />
  {:else if cell?.editable && field}
    <button type="button" class="addr" tabindex="-1" title="Kliknij, aby zmienić" onclick={(e) => edit(e, field)}
      >{text}</button
    >
  {:else}
    <span class="addr">{text}</span>
  {/if}
{/snippet}

<div class="fb-wrap" class:hot class:online>
  <i class="stub left"></i>
  <div class="fb">
    <div class="fb-h">
      <span class="mn">{title}</span>
      {#if subtitle}<span class="sub">{@render value(subtitle, subtitleField)}</span>{/if}
      {#if online}<span class="live-dot" title="Live process values">●</span>{/if}
    </div>
    <div class="fb-b">
      {#each rows as r (r.k)}
        <div class="fb-row" class:live={r.live}>
          <span class="k">{r.k}</span>
          <span class="mid">
            {@render value(r.v, r.field)}
            {#if r.val != null && r.val !== ""}
              <span class="val" title="Live value">{r.val}</span>
            {/if}
          </span>
        </div>
      {/each}
    </div>
  </div>
  <i class="stub right"></i>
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
  .fb-wrap.hot .stub,
  .fb-wrap.online .stub {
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
  .fb-h .sub {
    font-family: var(--font-mono);
    font-size: 9px;
    font-weight: 700;
    color: #dbeafe;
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
    background: linear-gradient(180deg, #16a34a, #15803d);
  }
  .fb-b {
    padding: 3px 0;
  }
  .fb-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-family: var(--font-mono);
    font-size: 9.5px;
    height: 17px;
    box-sizing: border-box;
    padding: 0 7px;
  }
  .fb-row .k {
    color: var(--text-muted);
    font-weight: 600;
    flex-shrink: 0;
  }
  .mid {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    justify-content: flex-end;
  }
  .addr {
    color: var(--text-strong);
    font-weight: 700;
    white-space: nowrap;
  }
  .val {
    font-weight: 800;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: var(--accent-text);
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--border));
    padding: 0 5px;
    border-radius: 3px;
    min-width: 2.4em;
    text-align: right;
    line-height: 1.3;
  }
  button.addr {
    border: 1px solid transparent;
    border-radius: 3px;
    background: transparent;
    font: inherit;
    font-weight: 700;
    line-height: 1.2;
    padding: 0 3px;
    margin-right: -4px;
    cursor: text;
  }
  button.addr:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .sub .addr {
    color: inherit;
  }
  .sub button.addr:hover {
    border-color: #dbeafe;
    background: rgba(255, 255, 255, 0.18);
  }
  .fb-row.live .addr {
    color: var(--accent-text);
  }
  .fb-wrap.hot .addr,
  .fb-wrap.online .addr {
    color: var(--green-text);
  }
  .fb-wrap.hot .val,
  .fb-wrap.online .val {
    color: var(--green-text);
    background: var(--green-soft);
    border-color: color-mix(in srgb, var(--green) 45%, transparent);
  }
</style>
