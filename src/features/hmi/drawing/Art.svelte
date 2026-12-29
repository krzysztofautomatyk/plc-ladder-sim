<script lang="ts" module>
  import { readSvg, type Drawing } from "./svg";

  /** Every drawing is read once, however many items show it. */
  const read = new Map<string, Drawing | { error: string }>();
  export function drawingOf(svg: string): Drawing | { error: string } {
    let found = read.get(svg);
    if (!found) {
      if (read.size > 500) read.clear();
      read.set(svg, (found = readSvg(svg)));
    }
    return found;
  }
</script>

<script lang="ts">
  /** A symbol as it looks now, stretched to its size. */
  import { paint } from "./paint";
  import { build, type Built } from "./svg";
  import type { Look } from "../types";

  let { svg, w, h, looks }: { svg: string; w: number; h: number; looks: Map<string, Look> } = $props();
  const uid = $props.id();
  let host = $state<SVGGElement>();
  let built = $state.raw<Built | null>(null);
  const drawing = $derived(drawingOf(svg));
  const place = $derived("error" in drawing ? "" : `scale(${w / drawing.box.w} ${h / drawing.box.h}) translate(${-drawing.box.x} ${-drawing.box.y})`);

  $effect(() => {
    if (!host || "error" in drawing) return;
    const next = build(drawing.art, uid);
    host.replaceChildren(...next.nodes);
    built = next;
  });
  $effect(() => {
    if (built) paint(built, looks);
  });
</script>

{#if "error" in drawing}
  <rect width={w} height={h} fill="#fee2e2" stroke="#dc2626" stroke-dasharray="4 3"><title>{drawing.error}</title></rect>
{:else}
  <g bind:this={host} transform={place}></g>
{/if}
