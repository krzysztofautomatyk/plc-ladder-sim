<script lang="ts">
  /** Changes a network of LAD or FBD. Boxes find their places by themselves; one says what is
      connected to what. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import {
    addPart, callPart, connect, cut, insertBefore, INSTRUCTIONS, isOutput, negate, newPart, openPins, operandOf, removePart, resize, setChoice, setInstance, setOperand,
    type Instruction,
  } from "./edit";
  import GraphSvg from "./GraphSvg.svelte";
  import { layoutGraph } from "./graphLayout";
  import { mirror } from "../mirror.svelte";
  import type { MirrorGraph } from "../../../shared/types/mirror";

  let { graph, ladder, names, change }: { graph: MirrorGraph; ladder: boolean; /** For the operands. */ names: string[]; change: (graph: MirrorGraph, kind?: string) => void } = $props();

  const uid = $props.id();
  interface Spot {
    part: number;
    pin: string;
  }
  let chosen = $state(0);
  /** The pin that is written to, and the one that a wire begins at. */
  let writing = $state<(Spot & { text: string; x: number; y: number }) | null>(null);
  let from = $state<Spot | null>(null);
  let search = $state("");
  const plan = $derived(layoutGraph(graph, ladder, (text) => mirror.shown(text)));
  const part = $derived(graph.parts.find((p) => p.id === chosen));
  const missing = $derived(openPins(graph));
  const wanted = $derived(search.trim().toLowerCase());
  const palette = $derived.by(() => {
    const all = INSTRUCTIONS().filter((i) => (!i.only || i.only === (ladder ? "LAD" : "FBD")) && (!wanted || `${i.title} ${i.name}`.toLowerCase().includes(wanted)));
    return [...new Set(all.map((i) => i.group))].map((group) => ({ group, all: all.filter((i) => i.group === group) }));
  });
  const blocks = $derived(
    wanted.length > 1 ? [...mirror.byName.values()].filter((i) => i.kind === "block" && ["FB", "FC"].includes(i.class ?? "") && i.name.toLowerCase().includes(wanted)).slice(0, 12) : [],
  );
  const hints = $derived.by(() => {
    const text = writing?.text.toLowerCase() ?? "";
    return text ? names.filter((n) => n.toLowerCase().includes(text)).slice(0, 40) : names.slice(0, 40);
  });

  /** Where every pin is, also the ones above a box. */
  const pins = $derived(
    plan.boxes.flatMap((b) => {
      if (!b.part) return [];
      const above = ["operand", "bit"].filter((n) => b.part!.reads?.[n] !== undefined || b.part!.open?.includes(n));
      return [
        ...b.left.map((p) => ({ part: b.id, pin: p.name, x: b.x, y: b.y + p.y, out: false, text: p.text })),
        ...b.right.map((p) => ({ part: b.id, pin: p.name, x: b.x + b.width, y: b.y + p.y, out: true, text: p.text })),
        ...above.map((n, i) => ({ part: b.id, pin: n, x: b.x + b.width / 2, y: b.y - 8 - i * 15, out: false, text: operandOf(b.part!, n) })),
      ];
    }),
  );

  function add(what: Instruction) {
    const fresh = newPart(graph, what);
    // A chosen input gets the box in front of it.
    const goal = writing && !isOutput(graph.parts.find((p) => p.id === writing!.part)!, writing.pin) ? writing : null;
    const added = goal ? insertBefore(graph, fresh, goal.part, goal.pin) : addPart(graph, fresh);
    // In LAD a new contact or coil begins at the power rail.
    change(!goal && ladder && what.ins[0] === "in" ? connect(added, 0, "", fresh.id, "in") : added);
    chosen = fresh.id;
    writing = null;
  }
  async function call(id: number) {
    await mirror.load(id);
    const item = mirror.item(id);
    if (!item) return;
    const fresh = callPart(graph, item);
    change(addPart(graph, fresh));
    chosen = fresh.id;
  }
  function pick(e: MouseEvent, p: (typeof pins)[number]) {
    e.stopPropagation();
    if (from && !p.out && !["operand", "bit", "label"].includes(p.pin)) {
      change(connect(graph, from.part, from.pin, p.part, p.pin));
      from = null;
      return;
    }
    from = null;
    chosen = p.part;
    writing = { part: p.part, pin: p.pin, text: operandOf(graph.parts.find((x) => x.id === p.part)!, p.pin), x: p.x, y: p.y };
  }
  function write() {
    if (!writing) return;
    const { part, pin, text } = writing;
    writing = null;
    change(setOperand(graph, part, pin, text));
  }
  function key(e: KeyboardEvent) {
    if (e.key === "Delete" && chosen && !writing) {
      change(removePart(graph, chosen));
      chosen = 0;
      e.preventDefault();
    } else if (e.key === "Escape") {
      writing = null;
      from = null;
    }
  }
  const wired = (s: Spot) => graph.wires.some(([, , to, pin]) => to === s.part && pin === s.pin);
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="editor" tabindex="0" role="group" aria-label={t("Edytor sieci")} onkeydown={key}>
  <div class="palette">
    <input type="search" placeholder={t("Instrukcja albo blok…")} aria-label={t("Szukaj instrukcji")} bind:value={search} />
    {#each palette as g (g.group)}
      <details open={!!wanted || g.group === t("Logika")}>
        <summary>{g.group}</summary>
        {#each g.all as i (i.name)}<button type="button" onclick={() => add(i)}>{i.title}</button>{/each}
      </details>
    {/each}
    {#each blocks as b (b.id)}<button type="button" class="s7-{b.class?.toLowerCase()}" onclick={() => void call(b.id)}>{b.name}</button>{/each}
  </div>
  <div class="work">
    <div class="tools">
      {#if from}<b>{t("Kliknij wejście, do którego ma iść przewód.")}</b> <button type="button" class="tia-btn" onclick={() => (from = null)}>{t("Anuluj")}</button>
      {:else if part}
        <b>{part.name}</b>
        {#if part.instance !== undefined || part.call === "FB" || INSTRUCTIONS().find((i) => i.name === part.name)?.instance}
          <label>{t("Instancja")} <input list="names" value={part.instance ?? ""} onchange={(e) => change(setInstance(graph, part.id, e.currentTarget.value))} /></label>
        {/if}
        {#each part.choices ?? [] as [key, value] (key)}
          <label>{key === "DestType" ? t("na") : t("Typ")}
            <select {value} onchange={(e) => change(setChoice(graph, part.id, key, e.currentTarget.value))}>
              {#each [...new Set([value, "Int", "DInt", "UInt", "Real", "LReal", "Word", "DWord", "Byte", "Time", "LTime", "SInt", "USInt", "UDInt", "Char"])] as t (t)}<option>{t}</option>{/each}
            </select>
          </label>
        {/each}
        {#if part.card}
          <button type="button" class="tia-btn" onclick={() => change(resize(graph, part.id, 1))}>{t("+ wejście")}</button>
          <button type="button" class="tia-btn" disabled={part.card < 3} onclick={() => change(resize(graph, part.id, -1))}>{t("− wejście")}</button>
        {/if}
        <button type="button" class="tia-btn" onclick={() => (change(removePart(graph, part.id)), (chosen = 0))}><Icon name="trash" size={12} /> {t("Usuń")}</button>
      {:else}<span>{t("Dodaj instrukcję z lewej. Kliknij pin, aby wpisać zmienną; z wyjścia możesz poprowadzić przewód.")}</span>{/if}
    </div>
    <div class="paper">
      {#if graph.parts.length}
        <GraphSvg {graph} {ladder} />
        <svg class="hits" width={plan.width} height={plan.height + 6} viewBox="0 -4 {plan.width} {plan.height + 6}" role="presentation" onclick={() => ((chosen = 0), (writing = null))}>
          {#each plan.boxes as b (b.id)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <rect class="box" class:chosen={chosen === b.id} x={b.x} y={b.y} width={b.width} height={b.height} role="button" tabindex="-1" aria-label={b.title || b.part?.name} onclick={(e) => (e.stopPropagation(), (chosen = b.id), (writing = null))} />
          {/each}
          {#if ladder && from === null}<circle class="pin" cx="8" cy="6" r="5" role="presentation"><title>{t("Szyna zasilająca")}</title></circle>{/if}
          {#each pins as p (`${p.part}|${p.pin}`)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <circle
              class="pin"
              class:out={p.out}
              class:missing={missing.some((m) => m.part === p.part && m.pin === p.pin)}
              cx={p.x + (p.out ? 6 : ["operand", "bit"].includes(p.pin) ? 0 : -6)}
              cy={p.y}
              r="5.5"
              role="button"
              tabindex="-1"
              aria-label="{p.pin} {p.text}"
              onclick={(e) => pick(e, p)}><title>{p.pin}{p.text ? ` = ${p.text}` : ""}</title></circle>
          {/each}
        </svg>
        {#if writing}
          {@const w = writing}
          <form class="write" style:left="{Math.max(0, w.x - 120)}px" style:top="{w.y + 12}px" onsubmit={(e) => (e.preventDefault(), write())}>
            <!-- svelte-ignore a11y_autofocus -->
            <input autofocus list="{uid}-hints" aria-label={t("Zmienna przy {0}", w.pin)} placeholder={t("#zmienna, \"Tag\", 5")} bind:value={writing.text} />
            <datalist id="{uid}-hints">{#each hints as h (h)}<option value={h}></option>{/each}</datalist>
            <button type="submit" class="tia-btn tia-btn-primary" aria-label={t("Wpisz")}><Icon name="check" size={12} /></button>
            {#if !["operand", "bit", "label"].includes(w.pin)}
              <button type="button" class="tia-btn" title={t("Neguj")} onclick={() => (change(negate(graph, w.part, w.pin)), (writing = null))}>NOT</button>
              {#if isOutput(graph.parts.find((p) => p.id === w.part)!, w.pin)}
                <button type="button" class="tia-btn" onclick={() => ((from = { part: w.part, pin: w.pin }), (writing = null))}>{t("Przewód do…")}</button>
              {:else if wired(w)}
                <button type="button" class="tia-btn" onclick={() => (change(cut(graph, w.part, w.pin)), (writing = null))}>{t("Odłącz")}</button>
              {:else if ladder}
                <button type="button" class="tia-btn" onclick={() => (change(connect(graph, 0, "", w.part, w.pin)), (writing = null))}>{t("Do szyny")}</button>
              {/if}
            {/if}
          </form>
        {/if}
      {:else}<p class="blank">{t("Pusta sieć. Wybierz instrukcję z lewej.")}</p>{/if}
    </div>
  </div>
</div>

<style>
  .editor {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: 12px;
    font-size: 12px;
  }
  .palette {
    display: grid;
    align-content: start;
    gap: 4px;
    max-height: 420px;
    overflow-y: auto;
  }
  .palette input {
    width: 100%;
  }
  .palette button {
    display: block;
    width: 100%;
    margin: 2px 0;
    padding: 3px 7px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--bg-card-2);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .palette button:hover {
    border-color: var(--accent);
  }
  summary {
    cursor: pointer;
    color: var(--text-muted);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    min-height: 30px;
    margin-bottom: 8px;
    color: var(--text-muted);
  }
  .tools input {
    width: 170px;
  }
  .paper {
    position: relative;
    min-height: 90px;
    padding-bottom: 46px;
    overflow: auto;
  }
  .hits {
    position: absolute;
    top: 0;
    left: 0;
  }
  .box {
    fill: transparent;
    cursor: pointer;
  }
  .box:hover {
    stroke: var(--accent);
    stroke-dasharray: 3 2;
  }
  .box.chosen {
    stroke: var(--accent);
    stroke-width: 2;
  }
  .pin {
    fill: var(--accent);
    opacity: 0.25;
    cursor: pointer;
  }
  .pin.out {
    fill: var(--green);
  }
  .pin.missing {
    fill: var(--red);
    opacity: 0.7;
  }
  .pin:hover {
    opacity: 1;
  }
  .write {
    position: absolute;
    z-index: 5;
    display: flex;
    gap: 5px;
    padding: 6px;
    border: 1px solid var(--accent);
    border-radius: 6px;
    background: var(--bg-card);
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.3);
  }
  .write input {
    width: 230px;
    font-family: var(--font-mono);
  }
  .blank {
    color: var(--text-muted);
  }
</style>
