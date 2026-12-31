<script lang="ts">
  /** All versions, the newest first; a click shows what one has changed. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import type { GithubChange, GithubVersion } from "../../shared/types/github";
  import ChangeList from "./ChangeList.svelte";
  import { comparison } from "./compare/comparison.svelte";
  import { github } from "./github.svelte";
  import { explain } from "./words";

  let open = $state("");
  let changes = $state.raw<GithubChange[] | null>(null);
  let problem = $state("");
  /** The version that is in the window now, when the project is exactly one of them. */
  const here = $derived(github.link?.edited ? undefined : (github.visited?.id ?? (github.link && !github.link.changes.length ? github.link.last?.id : undefined)));

  async function toggle(version: GithubVersion) {
    if (open === version.id) {
      open = "";
      return;
    }
    open = version.id;
    changes = null;
    problem = "";
    const res = await github.changesOf(version.id);
    if (open !== version.id) return;
    if (res.ok) changes = res.data ?? [];
    else problem = explain(res.error);
  }
</script>

<section>
  <h2>{t("Historia")}</h2>
  <ol>
    {#each github.versions as version (version.id)}
      <li>
        <button type="button" class="version" aria-expanded={open === version.id} onclick={() => void toggle(version)}>
          <span class="chev" class:open={open === version.id}><Icon name="chevron-right" size={12} /></span>
          <span class="titles">
            <span class="title">{version.title}</span>
            <small>{version.author} · {new Date(version.at).toLocaleString(localeTag())} · <span class="mono">{version.id.slice(0, 7)}</span></small>
          </span>
          {#if version.id === here}<span class="tia-badge run">{t("otwarta")}</span>{/if}
          {#if version.incoming}<span class="tia-badge warn">{t("do pobrania")}</span>
          {:else if version.unsent}<span class="tia-badge">{t("niewysłana")}</span>{/if}
        </button>
        {#if open === version.id}
          <div class="detail">
            {#if version.text}<p>{version.text}</p>{/if}
            {#if problem}<p role="alert">{problem}</p>
            {:else if !changes}<p>{t("Wczytywanie…")}</p>
            {:else if changes.length}<ChangeList {changes} />
            {:else}<p>{t("W projekcie nic się nie zmieniło.")}</p>{/if}
            <div class="row">
              <Button onclick={() => void comparison.show(version.parent ?? "nothing", version.id)}><Icon name="compare" size={16} /> {t("Pokaż zmiany graficznie")}</Button>
              {#if version.id !== here}
                <Button onclick={() => void comparison.show(version.id, "now")}><Icon name="compare" size={16} /> {t("Porównaj z obecnym projektem")}</Button>
                {#if !version.incoming}
                  <Button disabled={!!github.busy} onclick={() => void github.goTo(version)}><Icon name="undo" size={16} /> {t("Przejdź do tej wersji")}</Button>
                {/if}
              {/if}
              <Button disabled={!!github.busy} onclick={() => void github.saveVersionFile(version)}><Icon name="download" size={16} /> {t("Zapisz do pliku…")}</Button>
              {#if !version.unsent}
                <Button onclick={() => void github.page(version.id)}><Icon name="undock" size={16} /> {t("Pokaż na GitHubie")}</Button>
              {/if}
            </div>
          </div>
        {/if}
      </li>
    {:else}
      <li class="none">{t("Nie ma jeszcze żadnej wersji.")}</li>
    {/each}
  </ol>
  {#if github.hasMore}<Button onclick={() => void github.more()}>{t("Pokaż starsze")}</Button>{/if}
</section>

<style>
  ol {
    list-style: none;
    margin: 10px 0;
    padding: 0;
  }
  li {
    border-bottom: 1px solid var(--border-subtle);
  }
  .version {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 48px;
    padding: 6px 4px;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .version:hover {
    background: var(--bg-hover);
  }
  .chev {
    display: inline-grid;
  }
  .chev.open {
    transform: rotate(90deg);
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  .title {
    display: block;
    overflow-wrap: anywhere;
  }
  small {
    font-size: 12px;
    color: var(--text-muted);
  }
  .detail {
    display: grid;
    gap: 10px;
    padding: 0 0 14px 24px;
  }
  .detail p {
    margin: 0;
    white-space: pre-wrap;
    color: var(--text-muted);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .none {
    padding: 12px 4px;
    color: var(--text-muted);
  }
</style>
