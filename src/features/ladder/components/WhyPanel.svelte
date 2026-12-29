<script lang="ts">
  /**
   * What keeps an element off, below the diagram and live: the network stays in
   * view, so an input can be switched while the answer changes.
   */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { forceTarget } from "../../../shared/ladder/simulation";
  import { findElement, type WhyAnswer, type WhyNote, type WhyPlace, type WhyStep } from "../../../shared/ladder/whyOff";

  let { answer }: { answer: WhyAnswer } = $props();

  // A message stays until it is closed, so it moves above the panel instead of
  // covering the explanation.
  let height = $state(0);
  $effect(() => {
    const root = document.documentElement.style;
    root.setProperty("--toast-lift", `${height}px`);
    return () => root.removeProperty("--toast-lift");
  });

  function act(note: WhyNote) {
    if (note.action === "load") return void plc.pushProgram();
    const el = findElement(plc.programs, answer.elementId)?.el;
    if (!el || !("address" in el)) return;
    const { area, index, bit } = forceTarget(el.address);
    void plc.releaseForce(area, index, bit);
  }
</script>

{#snippet links(places: WhyPlace[])}
  {#if places.length}
    <span class="links">
      {#each places as p (p.elementId)}
        <button type="button" class="link" title={t("Przejdź tam i sprawdź ten element")} onclick={() => ladder.followWhy(p)}
          >→ {p.text}</button
        >
      {/each}
    </span>
  {/if}
{/snippet}

{#snippet list(steps: WhyStep[])}
  <ul>
    {#each steps as step, i (i)}
      {#if "branches" in step}
        <li class="group">
          <strong>{t("Żadna z gałęzi równoległych nie przewodzi. Wystarczy jedna:")}</strong>
          <div class="branches">
            {#each step.branches as branch, b (b)}
              <div class="branch"><span class="no">{t("Gałąź {0}", b + 1)}</span>{@render list(branch)}</div>
            {/each}
          </div>
        </li>
      {:else}
        <li class:waits={step.waits}>
          <button
            type="button"
            class="what"
            title={t("Pokaż na schemacie")}
            onclick={() => plc.jumpToRung(answer.programId, answer.rungId, step.elementId)}
            >{step.title}</button
          >
          <span>{step.text}</span>
          {@render links(step.places)}
        </li>
      {/if}
    {/each}
  </ul>
{/snippet}

<section class="why" aria-label={t("Dlaczego nie działa?")} bind:offsetHeight={height}>
  <header>
    {#if ladder.canGoBack}
      <button type="button" class="ico" title={t("Wróć do poprzedniego elementu")} aria-label={t("Wróć")} onclick={() => ladder.backWhy()}
        ><Icon name="chevron-left" size={16} /></button
      >
    {/if}
    <span class="mark" class:ok={answer.works}><Icon name={answer.works ? "check" : "warning"} size={14} /></span>
    <h3>{answer.title}</h3>
    <span class="where">{answer.where}</span>
    <button type="button" class="ico end" title={t("Zamknij (Esc)")} aria-label={t("Zamknij")} onclick={() => ladder.closeWhy()}
      ><Icon name="x" size={16} /></button
    >
  </header>
  <div class="body">
    <p class="sum" aria-live="polite">{answer.summary}</p>
    {#each answer.notes as note (note.text)}
      <p class="note">
        <span>{note.text}</span>
        {#if note.action}
          <button type="button" class="tia-btn" onclick={() => act(note)}
            >{note.action === "load" ? t("Wgraj zmiany") : t("Zwolnij wymuszenie")}</button
          >
        {/if}
        {@render links(note.places ?? [])}
      </p>
    {/each}
    {#if answer.steps.length}
      <p class="cap">{answer.notes.length ? t("Według obecnych wartości blokuje:") : t("Blokuje:")}</p>
      {@render list(answer.steps)}
    {/if}
  </div>
</section>

<style>
  .why {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    max-height: 42%;
    border-top: 1px solid var(--border-strong);
    background: var(--bg-card);
    color: var(--text);
    font-size: 12.5px;
    line-height: 1.45;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px 5px 14px;
  }
  h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 700;
    color: var(--text-strong);
  }
  .where {
    color: var(--text-muted);
    font-size: 11.5px;
  }
  .mark {
    display: inline-grid;
    color: var(--amber-text);
  }
  .mark.ok {
    color: var(--green-text);
  }
  .ico {
    display: inline-grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
  }
  .ico:hover {
    background: var(--bg-hover);
    color: var(--text-strong);
  }
  .end {
    margin-left: auto;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    padding: 0 14px 12px;
    overflow: auto;
  }
  p,
  ul {
    margin: 0;
  }
  .sum {
    font-weight: 600;
    color: var(--text-strong);
  }
  .note {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    padding: 5px 10px;
    border-radius: 6px;
    background: var(--amber-soft);
    color: var(--amber-text);
    font-weight: 600;
  }
  .cap {
    color: var(--text-muted);
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 0;
    list-style: none;
  }
  li {
    padding-left: 10px;
    border-left: 3px solid var(--amber);
  }
  li.waits,
  li.group {
    border-left-color: var(--border-strong);
  }
  .what {
    margin-right: 6px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-strong);
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }
  .what:hover {
    text-decoration: underline;
  }
  .links {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    margin-left: 6px;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .branches {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    margin-top: 4px;
  }
  .branch {
    flex: 1 1 260px;
    min-width: 0;
  }
  .no {
    font-size: 11.5px;
    color: var(--text-muted);
  }
</style>
