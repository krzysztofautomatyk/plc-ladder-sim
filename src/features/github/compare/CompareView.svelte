<script lang="ts">
  /** Two branches or versions side by side: what differs on the left, the ladder of both in the middle. */
  import { tick, untrack } from "svelte";
  import Button from "../../../shared/components/Button.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import ChangeList from "../ChangeList.svelte";
  import { github } from "../github.svelte";
  import { kindName } from "../words";
  import BlockCompare from "./BlockCompare.svelte";
  import { countOf } from "./blocks";
  import { comparison } from "./comparison.svelte";
  import PointPicker from "./PointPicker.svelte";
  import ProgramCompare from "./ProgramCompare.svelte";
  import TagCompare from "./TagCompare.svelte";

  const SIGNS = { added: "+", removed: "−", changed: "~", same: "" };
  const TAGS = "#tags";
  const OTHERS = "#others";

  let chosen = $state("");
  let everything = $state(false);
  let pane = $state<HTMLElement>();
  let at = $state(-1);

  const difference = $derived(comparison.difference);
  const parts = $derived(
    difference
      ? [
          ...difference.blocks.map((b) => b.key),
          ...difference.programs.map((p) => p.key),
          ...(difference.tags.length ? [TAGS] : []),
          ...(difference.others.length ? [OTHERS] : []),
        ]
      : [],
  );
  /** Programs with networks to look at come before the ones that only call others. */
  const first = $derived(difference?.programs.find((p) => p.rows.some((r) => r.kind !== "same"))?.key ?? difference?.blocks.find((b) => countOf(b))?.key ?? parts[0] ?? "");
  const shown = $derived(parts.includes(chosen) ? chosen : first);
  const program = $derived(difference?.programs.find((p) => p.key === shown));
  const block = $derived(difference?.blocks.find((b) => b.key === shown));
  const count = $derived(block ? countOf(block) : (program?.rows.filter((r) => r.kind !== "same").length ?? 0));
  const tagsBefore = $derived([...(difference?.names.before?.tags ?? [])]);
  const tagsAfter = $derived([...(difference?.names.after?.tags ?? [])]);

  // The history is read again after every look at GitHub.
  $effect(() => {
    void github.versions;
    untrack(() => void comparison.loadBranches());
  });

  function choose(key: string) {
    chosen = key;
    at = -1;
    pane?.scrollTo({ top: 0 });
  }

  async function step(by: number) {
    at = Math.min(count - 1, Math.max(0, at + by));
    await tick();
    pane?.querySelectorAll('.row:not([data-kind="same"])')[at]?.scrollIntoView({ block: "start" });
  }

  async function compare(from: string, to: string) {
    at = -1;
    await comparison.choose(from, to);
  }
</script>

<div class="view">
  <header class="tia-page-header">
    <div class="points">
      <PointPicker label={t("Po lewej (przed)")} value={comparison.from} onchoose={(key) => void compare(key, comparison.to)} />
      <Button title={t("Zamień strony")} aria-label={t("Zamień strony")} onclick={() => void comparison.swap()}><Icon name="swap" size={16} /></Button>
      <PointPicker label={t("Po prawej (po)")} value={comparison.to} onchoose={(key) => void compare(comparison.from, key)} />
    </div>
    <div class="tia-actions">
      {#if github.account}
        <Button disabled={!!github.busy || comparison.loading} title={t("Pobierz listę gałęzi i wersji z GitHuba")} onclick={() => void comparison.refresh()}><Icon name="refresh" size={16} /> {t("Odśwież")}</Button>
      {/if}
      <Button title={t("Zamknij porównanie")} aria-label={t("Zamknij porównanie")} onclick={() => comparison.close()}><Icon name="x" size={16} /> {t("Zamknij")}</Button>
    </div>
  </header>

  {#if comparison.error}<p class="error" role="alert">{comparison.error}</p>{/if}
  {#if !difference}
    {#if !comparison.error}<p class="empty" aria-live="polite">{t("Porównywanie…")}</p>{/if}
  {:else if !parts.length}
    <p class="empty">{t("Obie strony są takie same.")}</p>
  {:else}
    <div class="main" aria-busy={comparison.loading}>
      <nav aria-label={t("Co się różni")}>
        {#each difference.blocks as b (b.key)}
          <button type="button" aria-current={shown === b.key} onclick={() => choose(b.key)}>
            <span class="sign {b.kind}" title={kindName(b.kind)}>{SIGNS[b.kind]}</span>
            <span class="name">{b.name}</span>
            <small>{b.language && b.language !== "DB" ? b.language : ""}</small>
          </button>
        {/each}
        {#each difference.programs as p (p.key)}
          <button type="button" aria-current={shown === p.key} onclick={() => choose(p.key)}>
            <span class="sign {p.kind}" title={kindName(p.kind === "same" ? "changed" : p.kind)}>{SIGNS[p.kind]}</span>
            <span class="name">{p.name}</span>
            <small>{p.rows.filter((r) => r.kind !== "same").length || ""}</small>
          </button>
        {/each}
        {#if difference.tags.length}
          <button type="button" aria-current={shown === TAGS} onclick={() => choose(TAGS)}>
            <span class="sign"><Icon name="tag" size={12} /></span><span class="name">{t("Tagi")}</span><small>{difference.tags.length}</small>
          </button>
        {/if}
        {#if difference.others.length}
          <button type="button" aria-current={shown === OTHERS} onclick={() => choose(OTHERS)}>
            <span class="sign"><Icon name="settings" size={12} /></span><span class="name">{t("Tabele i ustawienia")}</span><small>{difference.others.length}</small>
          </button>
        {/if}
      </nav>
      <section aria-label={t("Porównanie")}>
        {#if program || block}
          <div class="bar">
            <strong>{(program ?? block)!.name}</strong>
            <span class="legend"><i class="removed">−</i> {t("usunięto")} <i class="added">+</i> {t("dodano")} <i class="changed">~</i> {t("zmieniono")} <i class="changed">↔</i> {t("przeniesiono")}</span>
            <label><input type="checkbox" bind:checked={everything} /> {t("Pokaż też sieci bez zmian")}</label>
            <span class="steps">
              <Button disabled={at <= 0} title={t("Poprzednia zmiana")} aria-label={t("Poprzednia zmiana")} onclick={() => void step(-1)}><Icon name="arrow-up" size={16} /></Button>
              <span class="at">{at < 0 ? count : `${at + 1} / ${count}`}</span>
              <Button disabled={at >= count - 1} title={t("Następna zmiana")} aria-label={t("Następna zmiana")} onclick={() => void step(1)}><Icon name="arrow-down" size={16} /></Button>
            </span>
          </div>
        {/if}
        <div class="pane" bind:this={pane}>
          {#if program}
            {#key program.key}<ProgramCompare {program} {everything} {tagsBefore} {tagsAfter} />{/key}
          {:else if block}
            {#key block.key}<BlockCompare {block} {everything} />{/key}
          {:else if shown === TAGS}
            <TagCompare tags={difference.tags} />
          {:else}
            <ChangeList changes={difference.others} />
          {/if}
        </div>
      </section>
    </div>
  {/if}
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg-editor);
    container-type: inline-size;
  }
  .tia-page-header {
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .points {
    display: flex;
    flex: 1 1 380px;
    align-items: flex-end;
    gap: 8px;
    min-width: 0;
  }
  .error,
  .empty {
    margin: 0;
    padding: 12px 18px;
  }
  .error {
    border-left: 4px solid var(--red);
    background: var(--red-soft);
  }
  .main {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .main[aria-busy="true"] {
    opacity: 0.6;
  }
  nav {
    flex: 0 0 180px;
    overflow-y: auto;
    border-right: 1px solid var(--border);
    background: var(--bg-panel);
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 32px;
    padding: 4px 10px;
    border: 0;
    border-left: 3px solid transparent;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }
  nav button:hover {
    background: var(--bg-hover);
  }
  nav button[aria-current="true"] {
    border-left-color: var(--accent);
    background: var(--bg-active);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    font-size: 12px;
    color: var(--text-muted);
  }
  .sign,
  .legend i {
    display: inline-grid;
    place-items: center;
    width: 14px;
    font-family: var(--font-mono);
    font-style: normal;
    font-weight: 600;
  }
  .added {
    color: var(--green-text);
  }
  .removed {
    color: var(--red-text);
  }
  .changed {
    color: var(--amber-text);
  }
  /* Between two open panels the list goes on top, so that the ladder gets the whole width. */
  @container (max-width: 1000px) {
    .main {
      flex-direction: column;
    }
    nav {
      display: flex;
      flex: none;
      overflow: auto hidden;
      border-right: 0;
      border-bottom: 1px solid var(--border);
    }
    nav button {
      width: auto;
      flex: none;
      border-left: 0;
      border-bottom: 3px solid transparent;
    }
    nav button[aria-current="true"] {
      border-bottom-color: var(--accent);
    }
    section {
      min-height: 0;
    }
  }
  section {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 16px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-card);
    font-size: 12px;
  }
  .bar strong {
    font-size: 14px;
  }
  .legend {
    color: var(--text-muted);
  }
  .steps {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
  }
  .at {
    min-width: 40px;
    text-align: center;
  }
  .pane {
    flex: 1;
    min-height: 0;
    padding: 12px;
    overflow: auto;
  }
</style>
