<script lang="ts">
  /** Steps, actions and transitions of a GRAPH block. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { addStep, addTransition, editStep, editTransition, removeStep, removeTransition, setSides, sidesOf } from "./edit";
  import GraphEditor from "./GraphEditor.svelte";
  import type { MirrorBody } from "../../../shared/types/mirror";

  let { body, names, change }: { body: MirrorBody; names: string[]; change: (body: MirrorBody, kind?: string) => void } = $props();
  const q = $derived(body.sequence!);
  const QUALIFIERS = ["N", "S", "R", "D", "L", "S1 N", "S0 N", "S1 S", "S0 R", "V1 N", "-(C)- N", "S1 ON", "S1 OFF", "S1 CU", "S1 TL"];
  let open = $state<string>("");
  const numbers = (text: string) => [...text.matchAll(/\d+/g)].map((m) => Number(m[0])).filter((n) => q.steps.some((s) => s.number === n));
  const action = (step: number, at: number, i: 0 | 1, value: string) => {
    const s = q.steps.find((s) => s.number === step)!;
    change(editStep(body, step, { actions: s.actions.map((a, n) => (n === at ? (i ? [a[0], value] : [value, a[1]]) : a)) }), `a${step}.${at}.${i}`);
  };
</script>

<datalist id="qualifiers">{#each QUALIFIERS as k (k)}<option value={k}></option>{/each}</datalist>
<section>
  <h2>{t("Kroki")} <button type="button" class="tia-btn" onclick={() => change(addStep(body))}>{t("+ Krok")}</button></h2>
  {#each q.steps as s (s.number)}
    <div class="step" class:init={s.init}>
      <div class="row">
        <b>S{s.number}</b>
        <input aria-label={t("Nazwa kroku")} value={s.name} onchange={(e) => change(editStep(body, s.number, { name: e.currentTarget.value.trim() || s.name }))} />
        <label><input type="radio" name="init" checked={s.init} onchange={() => change(editStep(body, s.number, { init: true }))} /> {t("początkowy")}</label>
        <button type="button" class="tia-btn" onclick={() => change(editStep(body, s.number, { actions: [...s.actions, ["N", ""]] }))}>{t("+ Akcja")}</button>
        <button type="button" class="tia-btn" disabled={q.steps.length < 2} onclick={() => change(removeStep(body, s.number))}>{t("Usuń krok")}</button>
      </div>
      {#each s.actions as [head, text], n (n)}
        <div class="row">
          <input class="head" list="qualifiers" aria-label={t("Kwalifikator")} value={head} oninput={(e) => action(s.number, n, 0, e.currentTarget.value)} />
          <input class="wide" list="names" aria-label={t("Akcja")} placeholder={t("\"Tag\", \"Tag\", T#5s albo \"a\" := \"b\" + 1;")} value={text} oninput={(e) => action(s.number, n, 1, e.currentTarget.value)} />
          <button type="button" class="tia-btn" aria-label={t("Usuń akcję")} onclick={() => change(editStep(body, s.number, { actions: s.actions.filter((_, i) => i !== n) }))}>×</button>
        </div>
      {/each}
      {#each s.conditions as [kind, graph], n (n)}
        {@const key = `S${s.number}${n}`}
        <button type="button" class="link" onclick={() => (open = open === key ? "" : key)}>{open === key ? "▾" : "▸"} {kind}{graph.parts.length > 1 || Object.keys(graph.parts[0]?.reads ?? {}).length ? "" : t(" (brak)")}</button>
        {#if open === key}
          <GraphEditor {graph} ladder={false} {names} change={(g, k) => change(editStep(body, s.number, { conditions: s.conditions.map((c, i) => (i === n ? [c[0], g] : c)) }), k)} />
        {/if}
      {/each}
    </div>
  {/each}
  <h2>{t("Przejścia")} <button type="button" class="tia-btn" onclick={() => change(addTransition(body, q.steps.at(-1)!.number, q.steps[0]!.number))}>{t("+ Przejście")}</button></h2>
  {#each q.transitions as transition (transition.number)}
    {@const sides = sidesOf(q, transition.number)}
    {@const key = `T${transition.number}`}
    <div class="step">
      <div class="row">
        <b>T{transition.number}</b>
        <input aria-label={t("Nazwa przejścia")} value={transition.name} onchange={(e) => change(editTransition(body, transition.number, { name: e.currentTarget.value.trim() || transition.name }))} />
        <label>{t("z kroków")} <input class="head" value={sides.from.map((n) => `S${n}`).join(", ")} onchange={(e) => change(setSides(body, transition.number, numbers(e.currentTarget.value), sides.to))} /></label>
        <label>{t("do kroków")} <input class="head" value={sides.to.map((n) => `S${n}`).join(", ")} onchange={(e) => change(setSides(body, transition.number, sides.from, numbers(e.currentTarget.value)))} /></label>
        <button type="button" class="tia-btn" onclick={() => (open = open === key ? "" : key)}>{open === key ? t("Zwiń") : t("Warunek")}</button>
        <button type="button" class="tia-btn" onclick={() => change(removeTransition(body, transition.number))}>{t("Usuń")}</button>
      </div>
      {#if !sides.from.length || !sides.to.length}<p class="wrong">{t("Przejście musi mieć krok przed sobą i za sobą.")}</p>{/if}
      {#if open === key}
        <GraphEditor graph={transition.graph ?? { parts: [{ id: 21, name: "TrCoil", open: ["in"] }], wires: [] }} ladder={transition.language.startsWith("LAD")} {names} change={(graph, k) => change(editTransition(body, transition.number, { graph }), k)} />
      {/if}
    </div>
  {/each}
</section>

<style>
  section {
    padding: 0 16px 12px;
    font-size: 12px;
  }
  h2 {
    display: flex;
    gap: 10px;
    align-items: center;
    margin: 12px 0 8px;
    font-size: 13.5px;
  }
  .step {
    margin: 8px 0;
    padding: 8px 12px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: var(--bg-card);
  }
  .init {
    border: 3px double var(--accent);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin: 4px 0;
  }
  label {
    display: flex;
    gap: 5px;
    align-items: center;
    color: var(--text-muted);
  }
  .head {
    width: 90px;
  }
  .wide {
    flex: 1;
    min-width: 220px;
    font-family: var(--font-mono);
  }
  .link {
    display: block;
    padding: 2px 0;
    border: 0;
    background: none;
    color: var(--text-muted);
    font: inherit;
    cursor: pointer;
  }
  .wrong {
    margin: 4px 0;
    color: var(--red-text);
  }
</style>
