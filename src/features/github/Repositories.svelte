<script lang="ts">
  /** The repositories of the user: a project from one, or the open project into an empty one. */
  import { onMount } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { github } from "./github.svelte";

  let { canConnect }: { canConnect: boolean } = $props();
  let search = $state("");
  let all = $state(false);
  const holds = (name: string) => github.contents[name];
  const projects = $derived((github.repositories ?? []).filter((r) => holds(r.full_name) === "project"));
  /** Projects first. The others are shown when they are asked for, or while no project is known. */
  const wanted = $derived.by(() => {
    const words = search.trim().toLowerCase();
    const rest = (github.repositories ?? []).filter((r) => holds(r.full_name) !== "project");
    const list = all || words || github.looking || !projects.length ? [...projects, ...rest] : projects;
    return list.filter((r) => `${r.full_name} ${r.description ?? ""}`.toLowerCase().includes(words));
  });

  onMount(() => {
    if (!github.repositories) void github.loadRepositories();
  });
</script>

<section>
  <h2>{t("Otwórz projekt z GitHuba")}</h2>
  {#if !github.repositories}
    <p>{t("Wczytywanie listy repozytoriów…")}</p>
  {:else}
    <p class="quiet wrap">{t("Oznaczone „projekt” mają plik .plcproj na głównej gałęzi. Inne gałęzie i foldery aplikacja sprawdza po kliknięciu „Otwórz”.")}</p>
    <div class="row">
      <input type="search" placeholder={t("Szukaj repozytorium…")} aria-label={t("Szukaj repozytorium…")} bind:value={search} />
      {#if github.looking}<span class="quiet" role="status">{t("Sprawdzam, gdzie są projekty…")}</span>
      {:else if projects.length}<label><input type="checkbox" bind:checked={all} /> {t("Pokaż pozostałe repozytoria")}</label>{/if}
    </div>
    <div class="list">
      <table class="tia-table">
        <tbody>
          {#each wanted as repo (repo.full_name)}
            <tr>
              <td>
                {repo.full_name}
                {#if holds(repo.full_name) === "project"}<span class="tia-badge run">{t("projekt")}</span>
                {:else if holds(repo.full_name) === "empty"}<span class="tia-badge">{t("puste")}</span>{/if}
                {#if repo.description}<small>{repo.description}</small>{/if}
              </td>
              <td class="quiet">{repo.private ? t("prywatne") : t("publiczne")}</td>
              <td class="quiet">{repo.pushed_at ? new Date(repo.pushed_at).toLocaleDateString(localeTag()) : ""}</td>
              <td class="do">
                <Button disabled={!!github.busy} aria-label={t("Otwórz {0}", repo.full_name)} onclick={() => void github.open(repo.full_name)}>{t("Otwórz")}</Button>
                {#if canConnect && !["project", "other"].includes(holds(repo.full_name) ?? "")}
                  <Button disabled={!!github.busy} aria-label={t("Wyślij tutaj: {0}", repo.full_name)} title={t("Wyślij otwarty projekt do tego repozytorium, jeśli jest puste")} onclick={() => void github.connect(repo.full_name)}>{t("Wyślij tutaj")}</Button>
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
  p {
    margin: 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
  }
  .row label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  input[type="search"] {
    flex: 0 1 360px;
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
  .wrap {
    white-space: normal;
  }
  .do {
    text-align: right;
    white-space: nowrap;
  }
</style>
