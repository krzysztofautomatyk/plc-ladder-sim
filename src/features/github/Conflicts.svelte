<script lang="ts">
  /** What was changed here and on GitHub: the user says which one counts. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import type { GithubSide } from "../../shared/types/github";
  import { github } from "./github.svelte";
  import { kindName, subject } from "./words";

  let choices = $state<Record<string, GithubSide>>({});
  const open = $derived(github.conflicts.filter((c) => !choices[c.key]).length);
  const all = (side: GithubSide) => (choices = Object.fromEntries(github.conflicts.map((c) => [c.key, side])));
</script>

<section>
  <h2>{t("Wybierz, która wersja ma zostać")}</h2>
  <p>{t("Te części zmieniono i tutaj, i na GitHubie. Pozostałe zmiany połączą się same. Obie wersje zostają w historii.")}</p>
  <table class="tia-table">
    <thead>
      <tr><th>{t("Co")}</th><th>{t("Moja wersja")}</th><th>{t("Wersja z GitHuba")}</th></tr>
    </thead>
    <tbody>
      {#each github.conflicts as conflict (conflict.key)}
        <tr>
          <td>{subject(conflict)}</td>
          {#each ["ours", "theirs"] as const as side (side)}
            <td>
              <label>
                <input type="radio" name={conflict.key} aria-label="{subject(conflict)}: {side === "ours" ? t("Moja wersja") : t("Wersja z GitHuba")}" checked={choices[conflict.key] === side} onchange={() => (choices[conflict.key] = side)} />
                {kindName(conflict[side])}
              </label>
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="row">
    <Button kind="primary" disabled={!!open || !!github.busy} onclick={() => void github.resolve($state.snapshot(choices))}>{t("Połącz")}</Button>
    <Button onclick={() => all("ours")}>{t("Wszędzie moja")}</Button>
    <Button onclick={() => all("theirs")}>{t("Wszędzie z GitHuba")}</Button>
    <Button onclick={() => github.dropConflicts()}>{t("Nie teraz")}</Button>
    {#if open}<span>{t("Do wyboru: {0}", open)}</span>{/if}
  </div>
</section>

<style>
  section {
    display: grid;
    gap: 12px;
    padding: 12px 16px;
    border-left: 4px solid var(--amber);
    background: var(--bg-card);
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
</style>
