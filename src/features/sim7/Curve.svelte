<script lang="ts">
  import { t } from "../../shared/i18n/index.svelte";
  /** The last values of one variable. */
  let { points }: { points: number[] } = $props();
  const WIDTH = 220;
  const HEIGHT = 26;
  const low = $derived(Math.min(...points));
  const high = $derived(Math.max(...points));
  const path = $derived(
    points
      .map((v, i) => {
        const y = high === low ? HEIGHT / 2 : HEIGHT - 3 - ((v - low) / (high - low)) * (HEIGHT - 6);
        const x = WIDTH - (points.length - 1 - i) * (WIDTH / 239);
        // Values hold until the next one, so the line goes in steps.
        return i ? `H${x.toFixed(1)}V${y.toFixed(1)}` : `M${x.toFixed(1)} ${y.toFixed(1)}`;
      })
      .join(""),
  );
</script>

{#if points.length > 1}
  <svg width={WIDTH} height={HEIGHT} role="img" aria-label={t("Od {0} do {1}", low, high)}><title>{t("od {0} do {1}", low, high)}</title><path d={path} /></svg>
{/if}

<style>
  svg {
    display: block;
    background: var(--bg-card-2);
    border-radius: 3px;
  }
  path {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.4;
  }
</style>
