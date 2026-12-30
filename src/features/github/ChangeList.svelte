<script lang="ts">
  /** What differs between two versions: programs with their networks before and after, tags, tables and settings. */
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import type { GithubChange } from "../../shared/types/github";
  import { kindName, subject } from "./words";

  let { changes }: { changes: GithubChange[] } = $props();
  const SIGNS = { added: "+", removed: "−", changed: "~" };
</script>

<ul>
  {#each changes as change, i (i)}
    <li>
      {#if change.networks.length}
        <details open={changes.length <= 3}>
          <summary>
            <span class="chev"><Icon name="chevron-right" size={12} /></span>
            <span class="sign {change.kind}" aria-hidden="true">{SIGNS[change.kind]}</span>
            <span class="what">{subject(change)}</span>
            <span class="kind">{kindName(change.kind)} · {t("sieci: {0}", change.networks.length)}</span>
          </summary>
          {#each change.networks as network, n (n)}
            <div class="network">
              <strong>{t("Sieć {0}", network.number)} · {kindName(network.kind)}</strong>
              {#if !network.before && !network.after && change.area === "block"}
                <p>{t("Rysunek obu wersji pokazuje przycisk „Pokaż zmiany graficznie”.")}</p>
              {:else if network.before === network.after}
                <p>{t("Zmieniły się tylko opisy albo ustawienia elementów.")}</p>
              {:else}
                {#if network.before}<pre class="before" aria-label={t("Przed zmianą")}>{network.before}</pre>{/if}
                {#if network.after}<pre class="after" aria-label={t("Po zmianie")}>{network.after}</pre>{/if}
              {/if}
            </div>
          {/each}
        </details>
      {:else}
        <div class="line">
          <span class="sign {change.kind}" aria-hidden="true">{SIGNS[change.kind]}</span>
          <span class="what">{subject(change)}</span>
          <span class="kind">{kindName(change.kind)}</span>
        </div>
      {/if}
    </li>
  {/each}
</ul>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    border-bottom: 1px solid var(--border-subtle);
  }
  summary,
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 32px;
    padding: 0 4px;
  }
  .line {
    padding-left: 24px;
  }
  summary {
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:hover {
    background: var(--bg-hover);
  }
  .chev {
    display: inline-grid;
  }
  details[open] .chev {
    transform: rotate(90deg);
  }
  .sign {
    width: 12px;
    font-family: var(--font-mono);
    font-weight: 600;
    text-align: center;
  }
  .added {
    color: var(--green-text);
  }
  .removed {
    color: var(--red-text);
  }
  .changed {
    color: var(--accent-text);
  }
  .what {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .kind {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .network {
    padding: 4px 4px 10px 24px;
  }
  .network strong {
    font-size: 12px;
  }
  .network p {
    margin: 4px 0 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  pre {
    margin: 4px 0 0;
    padding: 6px 8px;
    border-left: 4px solid var(--red);
    background: var(--red-soft);
    font-family: var(--font-mono);
    font-size: 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  pre.after {
    border-left-color: var(--green);
    background: var(--green-soft);
  }
</style>
