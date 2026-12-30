<script lang="ts">
  /** Steps and transitions of a GRAPH block, in the order of the sequence. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { netOf, type LiveNet } from "../../sim7/live";
  import { s7 } from "../../sim7/s7.svelte";
  import { quoted } from "../../mirror/data/dbTree";
  import SequenceChart from "./SequenceChart.svelte";
  import GraphSvg from "../ladfbd/GraphSvg.svelte";
  import type { MirrorNet, MirrorPart, MirrorSequence } from "../../../shared/types/mirror";

  let { sequence, nets, act }: { sequence: MirrorSequence; /** A click on an element while values are looked at. */ act?: (e: MouseEvent, part: MirrorPart, name: string) => void; /** Values of a simulated CPU. */ nets?: Map<string, LiveNet> } = $props();
  const pins = (of: string) => (nets ? netOf(nets, 1, of).pins : undefined);
  const bitOf = (name: string) => (nets && s7.instance ? `${s7.instance}.${quoted(name)}.X` : "");
  $effect(() => s7.want(sequence.steps.map((s) => bitOf(s.name))));
  const stands = (name: string) => s7.value(bitOf(name))?.value === "TRUE";

  let chosen = $state("");
  function choose(key: string) {
    chosen = key;
    document.getElementById(`list-${key}`)?.scrollIntoView({ block: "nearest" });
  }

  /** Where it goes on from here, through the branches between. */
  function after(from: string): string[] {
    const found = new Set<string>();
    const seen = new Set<string>();
    const look = (at: string) => {
      for (const [a, b] of sequence.links) {
        if (a !== at || seen.has(b)) continue;
        seen.add(b);
        if (b.startsWith("B")) look(b);
        else found.add(b);
      }
    };
    look(from);
    return [...found];
  }
  const transition = (key: string) => sequence.transitions.find((transition) => `T${transition.number}` === key);
  const step = (key: string) => sequence.steps.find((s) => `S${s.number}` === key);
</script>

{#snippet permanent(title: string, of: string, all: MirrorNet[] | undefined)}
  {#each all ?? [] as net, i (i)}
    {#if net.graph?.parts.length}
      <div class="permanent"><p class="kind">{title} {i + 1}</p><GraphSvg graph={net.graph} ladder={net.language.startsWith("LAD")} live={pins(of)} {act} /></div>
    {/if}
  {/each}
{/snippet}

{@render permanent(t("Permanent pre-instructions"), "before", sequence.before)}
<div class="chart"><SequenceChart {sequence} chosen={new Set([chosen])} {stands} {choose} /></div>
<ol>
  {#each sequence.steps as s (s.number)}
    <li>
      <div class="step" id="list-S{s.number}" class:init={s.init} class:stands={stands(s.name)}>
        <strong>S{s.number}</strong> {s.name}
        {#if s.actions.length}
          <table><tbody>{#each s.actions as [head, text], i (i)}<tr><td>{head}</td><td><code>{text}</code></td></tr>{/each}</tbody></table>
        {/if}
        {#each s.conditions as [kind, graph], i (i)}
          <!-- Every step has both; without anything in front of the coil they say nothing. -->
          {#if graph.parts.length > 1 || Object.keys(graph.parts[0]?.reads ?? {}).length}<p class="kind">{kind}</p><GraphSvg {graph} ladder live={pins(`S${s.number}${kind.startsWith("Super") ? "V" : "C"}`)} {act} />{/if}
        {/each}
      </div>
      {#each after(`S${s.number}`) as key (key)}
        {@const at = transition(key)}
        {#if at}
          <div class="transition">
            <span><strong>{key}</strong> {at.name} → {after(key).map((k) => `${k} ${step(k)?.name ?? ""}`).join(", ") || t("koniec")}</span>
            {#if at.graph?.parts.length}<div class="condition"><GraphSvg graph={at.graph} ladder={!at.language.startsWith("FBD")} live={pins(key)} {act} /></div>{/if}
          </div>
        {/if}
      {/each}
    </li>
  {/each}
</ol>
{@render permanent(t("Permanent post-instructions"), "after", sequence.after)}

<style>
  .chart {
    max-height: 70vh;
    margin: 12px 16px;
    overflow: auto;
    border: 1px solid var(--border);
  }
  ol {
    margin: 12px 16px;
    padding: 0;
    list-style: none;
    font-size: 12px;
  }
  .step {
    padding: 9px 12px;
    border: 1px solid var(--border-strong);
    background: var(--bg-card);
  }
  .init {
    border: 3px double var(--accent);
  }
  .stands {
    border-color: var(--green);
    background: var(--green-soft);
    box-shadow: 0 0 0 2px var(--green);
  }
  .transition {
    margin-left: 26px;
    padding: 8px 0 8px 16px;
    border-left: 2px solid var(--wire);
  }
  .condition {
    overflow-x: auto;
    padding-top: 6px;
  }
  .permanent {
    margin: 12px 16px;
    overflow-x: auto;
  }
  .kind {
    margin: 8px 0 2px;
    color: var(--text-muted);
  }
  td {
    padding: 2px 10px 2px 0;
    vertical-align: top;
  }
</style>
