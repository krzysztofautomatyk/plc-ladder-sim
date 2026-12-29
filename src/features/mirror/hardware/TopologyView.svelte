<script lang="ts">
  /** Which port is connected to which: the topology view of TIA Portal. */
  import { t } from "../../../shared/i18n/index.svelte";
  import DevicePicture from "./DevicePicture.svelte";
  import { BOX, KINDS, titleOf, topology } from "./hardware";
  import { mirror } from "../mirror.svelte";
  import { pictures } from "./pictures.svelte";

  const plan = $derived(topology(mirror.devices));
  let zoom = $state(1);
  let picked = $state("");
  /** The controller stands in the middle of its tree, so that is where to begin. */
  let canvas = $state<HTMLElement>();
  $effect(() => {
    const root = plan.nodes.find((n) => n.facts.kind === "plc") ?? plan.nodes[0];
    if (canvas && root) canvas.scrollTop = Math.max(0, root.y - canvas.clientHeight / 2);
  });
  const short = (text: string, most: number) => (text.length > most ? `${text.slice(0, most - 1)}…` : text);
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("Topology")}</h1>
    <p>{t("{0} urządzeń połączonych {1} kablami. Na linii są porty po obu stronach; linia przerywana zamyka pierścień.", plan.nodes.length, plan.edges.length)}</p>
  </div>
  <div class="tia-actions">
    <button type="button" class="tia-btn" aria-label={t("Pomniejsz")} onclick={() => (zoom = Math.max(0.3, zoom - 0.15))}>−</button>
    <button type="button" class="tia-btn" onclick={() => (zoom = 1)}>{Math.round(zoom * 100)}%</button>
    <button type="button" class="tia-btn" aria-label={t("Powiększ")} onclick={() => (zoom = Math.min(2, zoom + 0.15))}>+</button>
  </div>
</div>
<div class="canvas" bind:this={canvas}>
  <svg width={(plan.width + 40) * zoom} height={(plan.height + 30) * zoom} viewBox="-10 -10 {plan.width + 40} {plan.height + 30}" role="img" aria-label={t("Topologia sieci")}>
    {#each plan.edges as e, i (i)}
      {@const x1 = e.from.x + BOX.width}
      {@const y1 = e.from.y + BOX.height / 2}
      {@const y2 = e.to.y + BOX.height / 2}
      <g class="edge" class:extra={e.extra} class:picked={picked === e.from.facts.name || picked === e.to.facts.name}>
        {#if e.extra}
          <path d="M{x1 - 20} {e.from.y + BOX.height}Q{(x1 + e.to.x) / 2 + 40} {Math.max(e.from.y, e.to.y) + BOX.height + 20} {e.to.x + 20} {e.to.y + BOX.height}" />
        {:else}
          <path d="M{x1} {y1}H{x1 + 14}V{y2}H{e.to.x}" />
        {/if}
        <title>{e.from.facts.name} {e.ports} {e.to.facts.name}</title>
      </g>
    {/each}
    {#each plan.nodes as n (n.facts.name)}
      {@const left = pictures.of(n.facts.picture) ? 64 : 12}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <g
        class="node kind-{n.facts.kind}"
        transform="translate({n.x} {n.y})"
        role="link"
        tabindex="-1"
        onclick={() => mirror.openDevice(n.facts.name)}
        onpointerenter={() => (picked = n.facts.name)}
        onpointerleave={() => (picked = "")}
      >
        <rect width={BOX.width} height={BOX.height} rx="6" />
        {#if pictures.of(n.facts.picture)}<DevicePicture model={n.facts.picture} x={6} y={5} size={50} />{/if}
        <text class="name" x={left} y="21">{short(n.facts.name, 24)}</text>
        <text class="model" x={left} y="36">[{short(n.facts.model, 28)}]</text>
        <text class="model" x={left} y="50">{n.facts.nodes[0]?.address ?? ""}</text>
        <title>{titleOf(n.facts)} · {KINDS()[n.facts.kind].name}</title>
      </g>
    {/each}
  </svg>
</div>
{#if plan.alone.length}
  <p class="alone">{t("Bez zapisanego kabla: {0}", plan.alone.map((d) => d.name).join(", "))}</p>
{/if}

<style>
  .canvas {
    overflow: auto;
    height: calc(100vh - 230px);
    min-height: 320px;
    padding: 10px 16px;
  }
  .edge path {
    fill: none;
    stroke: var(--green);
    stroke-width: 1.6;
  }
  .extra path {
    stroke-dasharray: 5 4;
  }
  .picked path {
    stroke: var(--accent);
    stroke-width: 2.6;
  }
  .node {
    cursor: pointer;
  }
  .node rect {
    fill: var(--bg-card);
    stroke: var(--border-strong);
  }
  .node:hover rect {
    stroke: var(--accent);
    fill: var(--accent-soft);
  }
  .kind-plc rect {
    stroke: var(--accent);
    stroke-width: 2.5;
  }
  .kind-switch rect {
    fill: var(--green-soft);
  }
  .kind-drive rect {
    fill: var(--amber-soft);
  }
  .kind-hmi rect,
  .kind-pc rect {
    fill: var(--purple-soft);
  }
  text {
    fill: var(--text);
    font-size: 10.5px;
  }
  .name {
    font-size: 12px;
    font-weight: 700;
  }
  .model {
    fill: var(--text-muted);
  }
  .alone {
    padding: 0 16px 20px;
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
