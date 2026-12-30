<script lang="ts">
  import { t } from "../../shared/i18n/index.svelte";
  import type { S7Point } from "../../shared/types/s7";
  /** The last minute of one variable. */
  let { points }: { points: S7Point[] } = $props();
  const WIDTH = 220;
  const HEIGHT = 26;
  const low = $derived(Math.min(...points.map((p) => p[0])));
  const high = $derived(Math.max(...points.map((p) => p[1])));
  const path = $derived(
    points
      .map(([least, most, last], i) => {
        const y = (v: number) => (high === low ? HEIGHT / 2 : HEIGHT - 3 - ((v - low) / (high - low)) * (HEIGHT - 6)).toFixed(1);
        const x = WIDTH - (points.length - 1 - i) * (WIDTH / 239);
        // Values hold until the next one, so the line goes in steps.
        return `${i ? `H${x.toFixed(1)}` : `M${x.toFixed(1)} ${y(last)}`}V${y(least)}V${y(most)}V${y(last)}`;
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
  }
  path {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.4;
  }
</style>
