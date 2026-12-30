<script lang="ts">
  /** A block of an S7 program on both sides: code line by line, LAD, FBD and GRAPH as drawings. */
  import { SvelteSet } from "svelte/reactivity";
  import Icon from "../../../shared/components/Icon.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { mirror } from "../../mirror/mirror.svelte";
  import GraphSvg from "../../step7/ladfbd/GraphSvg.svelte";
  import SequenceChart from "../../step7/sequence/SequenceChart.svelte";
  import { pieces } from "../../step7/text/codeText";
  import { kindName } from "../words";
  import type { BlockDiff, CellRow, NetRow, NetSide } from "./blocks";
  import type { Line, LineRow } from "./lines";

  let { block, everything }: { block: BlockDiff; everything: boolean } = $props();
  /** Lines around a change that stay in sight. */
  const AROUND = 3;
  const opened = new SvelteSet<string>();
  const SIGNS = { added: "+", removed: "−", changed: "~", same: "" };

  type Part = { fold: false; line: LineRow } | { fold: true; key: string; count: number };
  function folded(row: NetRow): Part[] {
    const lines = row.lines!;
    const near = lines.map((_, i) => lines.slice(Math.max(0, i - AROUND), i + AROUND + 1).some((l) => l.kind !== "same"));
    const out: Part[] = [];
    let first = 0;
    lines.forEach((line, i) => {
      if (i === 0 || near[i] !== near[i - 1]) first = i;
      const key = `${row.key}:${first}`;
      if (near[i] || everything || opened.has(key)) return out.push({ fold: false, line });
      const last = out.at(-1);
      if (last?.fold) last.count += 1;
      else out.push({ fold: true, key, count: 1 });
    });
    return out;
  }
  /** Colours of the code, cut where the changed part begins and ends. */
  function spans(line: Line, language: string) {
    const [from, to] = line.part ?? [0, 0];
    const out: { text: string; kind: string; other: boolean }[] = [];
    let at = 0;
    for (const p of pieces(line.text, language === "STL" ? "STL" : "SCL")) {
      const cuts = [at, ...[from, to].filter((c) => c > at && c < at + p.text.length), at + p.text.length];
      for (let i = 1; i < cuts.length; i++) out.push({ text: line.text.slice(cuts[i - 1]!, cuts[i]!), kind: p.kind, other: cuts[i - 1]! >= from && cuts[i]! <= to });
      at += p.text.length;
    }
    return out;
  }
  const shown = $derived(block.rows.filter((r) => everything || r.kind !== "same"));
  const hidden = $derived(block.rows.length - shown.length);
</script>

{#snippet cells(title: string, heads: string[], rows: CellRow[])}
  <section class="row" data-kind="changed">
    <h3>{title}</h3>
    <div class="tia-table-wrap">
      <table class="tia-table">
        <thead><tr><th>{t("Zmiana")}</th>{#each heads as head (head)}<th>{head}</th>{/each}{#each heads as head (head)}<th>{head}</th>{/each}</tr></thead>
        <tbody>
          {#each rows as r (r.key)}
            <tr>
              <td>{kindName(r.kind)}</td>
              {#each heads as head, i (head)}<td class:first={!i} class:gone={!!r.before && r.before[i] !== r.after?.[i]} class:empty={!r.before}>{r.before?.[i] ?? ""}</td>{/each}
              {#each heads as head, i (head)}<td class:first={!i} class:come={!!r.after && r.before?.[i] !== r.after[i]} class:empty={!r.after}>{r.after?.[i] ?? ""}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
{/snippet}

{#snippet code(line: Line | null, side: "gone" | "come", kind: LineRow["kind"], language: string)}
  <span class="number" class:empty={!line}>{line?.number ?? ""}</span>
  <code class={[!line ? "empty" : kind === "same" ? "" : side]}>{#if line}<i class="sign">{kind === "same" ? " " : side === "gone" ? "−" : "+"}</i>{#each spans(line, language) as s, i (i)}<span class="k-{s.kind}" class:other={s.other}>{s.text}</span>{/each}{/if}</code>
{/snippet}

{#snippet drawing(side: NetSide | null, none: string)}
  {#if !side}<p class="none">{none}</p>
  {:else if side.net.graph?.parts.length}<GraphSvg graph={side.net.graph} ladder={side.net.language.endsWith("LAD")} marks={side.marks} />
  {:else if side.net.text}<pre>{side.net.text}</pre>
  {:else}<p class="none">{t("Pusta sieć")}</p>{/if}
{/snippet}

{#if block.notes.length}<ul class="notes">{#each block.notes as note, i (i)}<li>{note}</li>{/each}</ul>{/if}
<div class="rows">
  <div class="heads" aria-hidden="true"><span>{t("Przed zmianą")}</span><span>{t("Po zmianie")}</span></div>
  {#if block.tags.length}{@render cells(t("Tagi"), [t("Nazwa"), t("Adres"), t("Typ"), t("Opis")], block.tags)}{/if}
  {#if block.members.length}{@render cells(t("Interfejs i dane"), [t("Sekcja"), t("Nazwa"), t("Typ"), t("Wartość początkowa"), t("Opis")], block.members)}{/if}
  {#if block.sequence}
    {@const s = block.sequence}
    <article class="row" data-kind="changed" aria-label={t("Sekwencja GRAPH")}>
      <h3>{t("Sekwencja GRAPH")}</h3>
      <div class="pair">
        {#each [s.before, s.after] as one, i (i)}
          <div class="half" role="group" aria-label={i ? t("Po zmianie") : t("Przed zmianą")}>
            {#if one}<SequenceChart sequence={one} chosen={s.marked} choose={() => {}} />{:else}<p class="none">{i ? t("Tej sekwencji już nie ma") : t("Tej sekwencji tu nie było")}</p>{/if}
          </div>
        {/each}
      </div>
      <ul>{#each s.notes as note, i (i)}<li>{note}</li>{/each}</ul>
    </article>
  {/if}
  {#each shown as row (row.key)}
    {@const net = (row.after ?? row.before)!}
    <article class="row {row.kind}" data-kind={row.kind} aria-label={t("Sieć {0}", net.number)}>
      <h3><span class="mark {row.kind}">{SIGNS[row.kind]}</span> {t("Sieć {0}", row.before && row.after && row.before.number !== row.after.number ? `${row.before.number} → ${row.after.number}` : net.number)} <small>{net.net.language} {mirror.tr(net.net.title)}</small></h3>
      {#if row.lines}
        <div class="code" role="group" aria-label={t("Kod przed zmianą i po niej")}>
          {#each folded(row) as part, i (i)}
            {#if part.fold}
              <button type="button" class="fold" onclick={() => opened.add(part.key)}><Icon name="chevron-right" size={12} /> {t("Pokaż wiersze bez zmian: {0}", part.count)}</button>
            {:else}
              {@render code(part.line.before, "gone", part.line.kind, net.net.language)}
              {@render code(part.line.after, "come", part.line.kind, net.net.language)}
            {/if}
          {/each}
        </div>
      {:else}
        <div class="pair">
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (a wide network is scrolled with the arrow keys) -->
          <div class="half" role="group" tabindex="0" aria-label={t("Przed zmianą")}>{@render drawing(row.before, t("Tej sieci tu nie było"))}</div>
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (a wide network is scrolled with the arrow keys) -->
          <div class="half" role="group" tabindex="0" aria-label={t("Po zmianie")}>{@render drawing(row.after, t("Tej sieci już nie ma"))}</div>
        </div>
      {/if}
      {#if row.notes.length}<ul>{#each row.notes as note, i (i)}<li>{note}</li>{/each}</ul>{/if}
    </article>
  {/each}
  {#if hidden && !everything}<p class="none">{t("Sieci bez zmian: {0}", hidden)}</p>{/if}
</div>

<style>
  .rows {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .heads,
  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 0 8px;
  }
  .heads {
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
  }
  .row {
    scroll-margin: 12px;
    background: var(--bg-panel);
  }
  h3 {
    margin: 0;
    padding: 6px 10px;
    border-bottom: 1px solid var(--border-subtle);
    font-size: 14px;
  }
  h3 small {
    color: var(--text-muted);
    font-weight: 400;
  }
  .mark {
    font-family: var(--font-mono);
  }
  .mark.added {
    color: var(--green-text);
  }
  .mark.removed {
    color: var(--red-text);
  }
  .mark.changed {
    color: var(--amber-text);
  }
  .half {
    min-height: 40px;
    padding: 10px;
    overflow: auto;
    background: var(--bg-card);
  }
  .code {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 44px minmax(0, 1fr);
    font-family: var(--font-mono);
    font-size: 13px;
    line-height: 20px;
  }
  .number {
    padding-right: 8px;
    color: var(--text-faint);
    text-align: right;
    user-select: none;
  }
  code {
    min-height: 20px;
    padding-right: 6px;
    font: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .sign {
    display: inline-block;
    width: 16px;
    font-style: normal;
    text-align: center;
    user-select: none;
  }
  .gone {
    background: var(--red-soft);
  }
  .come {
    background: var(--green-soft);
  }
  .gone .other {
    background: color-mix(in srgb, var(--red) 38%, transparent);
  }
  .come .other {
    background: color-mix(in srgb, var(--green) 38%, transparent);
  }
  .empty {
    background: var(--bg-hover);
  }
  .k-word {
    color: var(--accent-text);
    font-weight: 600;
  }
  .k-comment {
    color: var(--green-text);
  }
  .k-text,
  .k-number {
    color: var(--purple);
  }
  .k-global {
    color: var(--amber-text);
  }
  .fold {
    display: flex;
    grid-column: 1 / -1;
    gap: 6px;
    align-items: center;
    justify-content: center;
    min-height: 24px;
    border: 1px dashed var(--border-subtle);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .fold:hover {
    background: var(--bg-hover);
    color: var(--text);
  }
  ul {
    margin: 0;
    padding: 8px 12px 8px 28px;
    border-left: 4px solid var(--amber);
    background: var(--bg-card);
    font-size: 13px;
    line-height: 1.6;
    user-select: text;
  }
  .notes {
    margin-bottom: 12px;
  }
  .none {
    margin: 0;
    padding: 6px;
    color: var(--text-muted);
  }
  pre {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 13px;
    white-space: pre-wrap;
  }
  td {
    user-select: text;
  }
  .first {
    border-left: 2px solid var(--border-strong);
  }
</style>
