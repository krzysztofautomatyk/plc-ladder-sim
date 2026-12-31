<script lang="ts">
  /** Why a repository did not open by itself: several places to choose from, or none and what can be done. */
  import { onMount } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { github, type Unopened } from "./github.svelte";

  let { found }: { found: Unopened } = $props();
  const SHOWN = 8;
  /** It stands far from the button that was clicked, also for a screen reader. */
  let place = $state<HTMLElement>();
  onMount(() => {
    place?.focus();
    place?.scrollIntoView({ block: "start" });
  });
  const others = $derived((github.repositories ?? []).filter((r) => github.contents[r.full_name] === "project" && r.full_name !== found.repository));
</script>

<section aria-labelledby="unopened" tabindex="-1" bind:this={place}>
  {#if found.kind === "choose"}
    <h2 id="unopened">{t("Który projekt otworzyć?")}</h2>
    <p>{t("{0}: wersje będą wysyłane do wybranej gałęzi i do tego samego pliku.", found.repository)}</p>
    <div class="list">
      <table class="tia-table">
        <thead><tr><th>{t("Gałąź")}</th><th>{t("Plik")}</th><th>{t("Ostatnia wersja")}</th><td></td></tr></thead>
        <tbody>
          {#each found.spots as spot (`${spot.branch}:${spot.file}`)}
            <tr>
              <td>{spot.branch}{#if spot.branch === found.main}<small>{t("gałąź główna")}</small>{/if}</td>
              <td class="mono">{spot.file}</td>
              <td>{spot.title}<small>{new Date(spot.at).toLocaleString(localeTag())}</small></td>
              <td class="do"><Button disabled={!!github.busy} aria-label={t("Otwórz {0}", `${spot.branch}: ${spot.file}`)} onclick={() => void github.open(found.repository, spot)}>{t("Otwórz")}</Button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <h2 id="unopened">{t("W repozytorium {0} nie ma projektu", found.repository)}</h2>
    <p>
      {t("Sprawdzone zostały wszystkie foldery na gałęziach: {0}. Nigdzie nie ma pliku .plcproj, a w takim pliku aplikacja trzyma projekt.",
        found.branches.length > SHOWN
          ? `${[found.main, ...found.branches.filter((b) => b !== found.main)].slice(0, SHOWN).join(", ")} ${t("i {0} więcej", found.branches.length - SHOWN)}`
          : found.branches.join(", "))}
    </p>
    <ul>
      {#if others.length}
        <li>
          {t("Projekt może być w innym repozytorium. Projekty mają:")}
          <span class="row">
            {#each others.slice(0, SHOWN) as repo (repo.full_name)}
              <Button disabled={!!github.busy} onclick={() => void github.open(repo.full_name)}>{repo.full_name}</Button>
            {/each}
          </span>
        </li>
      {/if}
      <li>{t("Na komputerze, na którym jest projekt, otwórz go i wejdź w widok GitHub. Pod nagłówkiem stoi nazwa repozytorium, do którego jest wysyłany.")}</li>
      <li>{t("Jeśli nie ma tam żadnej nazwy, projekt nie był jeszcze wysłany: wybierz „Utwórz repozytorium i wyślij”.")}</li>
    </ul>
  {/if}
  <div><Button disabled={!!github.busy} onclick={() => (github.unopened = null)}>{t("Zamknij")}</Button></div>
</section>

<style>
  section {
    display: grid;
    gap: 12px;
    padding: 14px 16px;
    border-left: 4px solid var(--amber);
    background: var(--bg-card);
  }
  p {
    margin: 0;
  }
  ul {
    display: grid;
    gap: 8px;
    margin: 0;
    padding-left: 18px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
  }
  .list {
    max-height: 320px;
    overflow: auto;
  }
  small {
    display: block;
    font-size: 12px;
    color: var(--text-muted);
  }
  .do {
    text-align: right;
  }
</style>
