<script lang="ts">
  /** Each front once in the page; the devices only point to it. */
  import { pictures } from "../hardware/pictures.svelte";
</script>

<svg class="defs" width="0" height="0" aria-hidden="true">
  {#each pictures.all as p (p.id)}
    <symbol id={p.id} viewBox="0 0 {p.width} {p.height}" overflow="hidden">
      {#each p.areas as a, i (i)}<path d={a.d} fill={a.fill} shape-rendering="crispEdges" />{/each}
      {#each p.shapes as s, i (i)}
        {#if s.k === "rect"}<rect x={s.x} y={s.y} width={s.w} height={s.h} fill={s.fill || "none"} stroke={s.stroke || "none"} stroke-width={s.line ?? 0} />
        {:else if s.k === "ellipse"}<ellipse cx={s.x + s.w / 2} cy={s.y + s.h / 2} rx={s.w / 2} ry={s.h / 2} fill={s.fill || "none"} stroke={s.stroke || "none"} stroke-width={s.line ?? 0} />
        {:else if s.k === "line"}<line x1={s.x} y1={s.y} x2={s.w} y2={s.h} stroke={s.stroke || "#59646b"} stroke-width={s.line || 1} />
        {:else if s.k === "path"}<path transform="translate({s.x} {s.y})" d={s.d} fill={s.fill || "none"} stroke={s.stroke || "none"} stroke-width={s.line ?? 0} />
        {:else}<text x={s.x + 1} y={s.y + (s.size ?? 8)} font-size={s.size ?? 8} fill={s.fill || "#1f262b"} transform={s.turn ? `rotate(${s.turn} ${s.x} ${s.y})` : undefined}>{s.d}</text>{/if}
      {/each}
    </symbol>
  {/each}
</svg>

<style>
  .defs {
    position: absolute;
  }
  text {
    font-family: Arial, sans-serif;
  }
</style>
