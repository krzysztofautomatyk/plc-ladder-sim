<script lang="ts">
  /** The repositories of the user: a project from one, or the open project into an empty one. */
  import { onMount } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { github } from "./github.svelte";

  let { canConnect }: { canConnect: boolean } = $props();
  let search = $state("");
  const found = $derived((github.repositories ?? []).filter((r) => `${r.full_name} ${r.description ?? ""}`.toLowerCase().includes(search.trim().toLowerCase())));

  onMount(() => {
    if (!github.repositories) void github.loadRepositories();
  });
</script>

<section>
  <h2>{t("Otwórz projekt z GitHuba")}</h2>
  {#if !github.repositories}
    <p>{t("Wczytywanie listy repozytoriów…")}</p>
  {:else}
    <input type="search" placeholder={t("Szukaj repozytorium…")} aria-label={t("Szukaj repozytorium…")} bind:value={search} />
    <div class="list">
      <table class="tia-table">
        <tbody>
          {#each found as repo (repo.full_name)}
            <tr>
              <td>
                {repo.full_name}
                {#if repo.description}<small>{repo.description}</small>{/if}
              </td>
              <td class="quiet">{repo.private ? t("prywatne") : t("publiczne")}</td>
              <td class="quiet">{repo.pushed_at ? new Date(repo.pushed_at).toLocaleDateString(localeTag()) : ""}</td>
              <td class="do">
                <Button disabled={!!github.busy} onclick={() => void github.open(repo.full_name)}>{t("Otwórz")}</Button>
                {#if canConnect}
                  <Button disabled={!!github.busy} title={t("Wyślij otwarty projekt do tego repozytorium, jeśli jest puste")} onclick={() => void github.connect(repo.full_name)}>{t("Wyślij tutaj")}</Button>
                {/if}
              </td>
            </tr>
          {:else}
            <tr><td colspan="4">{t("Nie znaleziono repozytorium.")}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 10px;
  }
  input {
    max-width: 360px;
  }
  .list {
    max-height: 420px;
    overflow: auto;
  }
  small {
    display: block;
    font-size: 12px;
    color: var(--text-muted);
  }
  .quiet {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .do {
    text-align: right;
    white-space: nowrap;
  }
</style>
