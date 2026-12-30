<script lang="ts">
  /** What stands in the chosen step or transition: name, actions, interlock and supervision, or the condition. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import type { MirrorGraph } from "../../../shared/types/mirror";
  import type { Desk } from "../desk/desk.svelte";
  import { toFbd, toLad } from "../ladfbd/convert";
  import NetworkEditor from "../ladfbd/NetworkEditor.svelte";
  import { localsOf } from "../model/operands";
  import type { Session } from "../session/session.svelte";
  import ActionTable from "./ActionTable.svelte";
  import { isStep, numberOf, waysOf } from "./chain";
  import { edit, rename, setInit, type Done } from "./ops";

  let { session, desk, key, run, choose }: { session: Session; desk: Desk; key: string; run: (done: Done) => void; choose: (key: string) => void } = $props();
  const q = $derived(session.body.sequence!);
  const step = $derived(isStep(key) ? q.steps.find((s) => s.number === numberOf(key)) : undefined);
  const way = $derived(isStep(key) ? undefined : q.transitions.find((x) => x.number === numberOf(key)));
  const behind = $derived(waysOf(q).get(key) ?? []);
  const nameOf = (k: string) => (isStep(k) ? q.steps : q.transitions).find((x) => x.number === numberOf(k))?.name ?? "";
  const usual = $derived(!q.transitions[0]?.language.startsWith("FBD"));
  const bare = (coil: string): MirrorGraph => ({ parts: [{ id: 21, name: coil, open: ["in"] }], wires: [] });
  const gates = (g: MirrorGraph) => g.parts.some((p) => p.name === "A" || p.name === "X");

  function speak() {
    const graph = way!.graph ?? bare("TrCoil");
    const ladder = !way!.language.startsWith("FBD");
    const done = ladder ? toFbd(graph) : toLad(graph);
    if ("why" in done) return void (plc.problem = done.why);
    session.set(edit(session.body, key, { language: ladder ? "FBD" : "LAD", graph: done.graph }));
  }
  const KINDS: Record<string, [string, string]> = $derived({
    Interlock: ["Interlock -(C)-", t("Warunek blokady: akcje z -(C)- działają tylko, gdy jest spełniony")],
    Supervision: ["Supervision -(V)-", t("Nadzór: gdy warunek jest spełniony, krok ma błąd i sekwencja nie idzie dalej")],
  });
  const order = $derived((step?.conditions ?? []).map((c, i) => ({ c, i })).sort((a, b) => a.c[0].localeCompare(b.c[0])));
</script>

{#if step || way}
  <div class="head">
    <b>{key}</b>
    <input class="name" aria-label={step ? t("Nazwa kroku") : t("Nazwa przejścia")} value={(step ?? way)!.name} onchange={(e) => { const field = e.currentTarget; const done = rename(session.body, key, field.value); run(done); if ("why" in done) field.value = (step ?? way)!.name; }} />
    {#if step}
      <label><input type="checkbox" checked={step.init} onchange={(e) => { const field = e.currentTarget; const done = setInit(session.body, key, field.checked); run(done); if ("why" in done) field.checked = true; }} /> {t("krok początkowy")}</label>
    {/if}
  </div>
{/if}
{#if step}
  <ActionTable actions={step.actions} steps={q.steps.map((s) => s.name)} scope={() => ({ ...desk.scope(), local: localsOf(session.body) })} change={(actions, kind) => session.set(edit(session.body, key, { actions }), kind && `${kind}${key}`)} />
  {#each order as { c: [kind, graph], i } (kind)}
    <h3 title={KINDS[kind]?.[1]}>{KINDS[kind]?.[0] ?? kind}</h3>
    <NetworkEditor sheet="c{key}:{i}" {graph} ladder={usual && !gates(graph)} {desk} change={(now, tag) => session.set(edit(session.body, key, { conditions: session.body.sequence!.steps.find((s) => s.number === step.number)!.conditions.map((c, n) => (n === i ? [c[0], now] : c)) }), tag && `${tag}c${key}:${i}`)} />
  {/each}
{/if}
{#if way}
  <h3>{t("Warunek przejścia")} <button type="button" title={t("Zmień język sieci")} onclick={speak}>{way.language.startsWith("FBD") ? "FBD" : "LAD"}</button></h3>
  <NetworkEditor sheet="t{key}" graph={way.graph?.parts.length ? way.graph : bare("TrCoil")} ladder={!way.language.startsWith("FBD")} {desk} change={(graph, tag) => session.set(edit(session.body, key, { graph }), tag && `${tag}t${key}`)} />
{/if}
{#if behind.length}
  <p>{t("Dalej:")} {#each behind as k (k)}<button type="button" onclick={() => choose(k)}>{k} {nameOf(k)}</button>{/each}</p>
{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin-bottom: 8px;
  }
  .name {
    flex: 1;
    min-width: 120px;
    font-weight: 600;
  }
  label {
    display: flex;
    gap: 5px;
    align-items: center;
  }
  h3 {
    margin: 14px 0 4px;
    font-size: 14px;
  }
  p {
    color: var(--text-muted);
  }
  button {
    margin-right: 8px;
    padding: 1px 8px;
    border: 1px solid var(--border);
    background: var(--bg-card-2);
    color: var(--accent-text);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
</style>
