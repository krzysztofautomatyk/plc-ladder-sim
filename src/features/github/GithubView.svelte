<script lang="ts">
  /** The project on GitHub: signing in, the first sending, changes since the last version, and the history. */
  import { onMount } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import Field from "../../shared/components/Field.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import ChangeList from "./ChangeList.svelte";
  import CompareView from "./compare/CompareView.svelte";
  import { comparison } from "./compare/comparison.svelte";
  import Conflicts from "./Conflicts.svelte";
  import { github } from "./github.svelte";
  import History from "./History.svelte";
  import Publish from "./Publish.svelte";
  import Repositories from "./Repositories.svelte";
  import SignIn from "./SignIn.svelte";
  import Unopened from "./Unopened.svelte";
  import Visiting from "./Visiting.svelte";
  import { unsaved } from "../../shared/stores/unsaved.svelte";

  let message = $state("");
  let another = $state(false);
  const link = $derived(github.link);
  const account = $derived(github.account);
  const busy = $derived(!!github.busy);
  const changes = $derived(link?.changes ?? []);

  onMount(async () => {
    await github.refresh();
    if (github.link && github.account) await github.lookQuietly();
  });

  /** What is written in a block but not saved in the project yet: no version has it, and no comparison shows it. */
  const drafts = $derived(unsaved.isDirty("blocks"));
  async function takeDrafts() {
    if (await unsaved.save("blocks")) await github.refresh();
  }

  async function save(send: boolean) {
    if (await github.saveVersion(message, send)) message = "";
  }
</script>

{#if link && comparison.project === plc.activeProjectId}
  <CompareView />
{:else}
<div class="view">
  <header class="tia-page-header">
    <div>
      <h1>GitHub</h1>
      <p>
        {#if link}{link.full_name} · {t("gałąź {0}", link.branch)} · {github.summary}
        {:else}{t("Wysyłaj projekt na GitHub, śledź zmiany i wracaj do starszych wersji. Nic nie wysyła się samo.")}{/if}
      </p>
    </div>
    <div class="tia-actions">
      {#if link}
        <Button kind="primary" onclick={() => void comparison.show()}><Icon name="compare" size={16} /> {t("Porównaj wersje")}</Button>
        <Button onclick={() => void github.page()}><Icon name="undock" size={16} /> {t("Otwórz na GitHubie")}</Button>
        {#if account}
          <Button disabled={busy} onclick={() => void github.look()}><Icon name="refresh" size={16} /> {t("Sprawdź GitHub")}</Button>
        {/if}
        <Button disabled={busy} onclick={() => void github.unlink()}>{t("Odłącz")}</Button>
      {/if}
      {#if account}
        <Button disabled={busy} title={t("Zalogowano jako {0}", account.login)} onclick={() => void github.signOut()}>{t("Wyloguj {0}", account.login)}</Button>
      {/if}
    </div>
  </header>

  <div class="content">
    <div class="says" aria-live="polite">
      {#if github.busy}<p class="busy">{github.busy}</p>
      {:else if github.error}<p class="error" role="alert">{github.error}</p>
      {:else if github.note}<p class="note">{github.note}</p>{/if}
    </div>

    {#if !github.status}
      {#if !github.error}<p>{t("Wczytywanie…")}</p>{/if}
    {:else}
      {#if !account}<SignIn />{:else if github.status.fleeting}
        <p class="error" role="alert">{t("System nie zapisał tokenu GitHub, więc po zamknięciu aplikacji trzeba będzie zalogować się ponownie.")}</p>
      {/if}
      {#if github.conflicts.length}<Conflicts />{/if}
      {#if github.unopened && account}<Unopened found={github.unopened} />{/if}
      {#if github.visited}<Visiting version={github.visited} />{/if}

      {#if link}
        <div class="columns">
          <section>
            <h2>{github.visited ? t("Czym ta wersja różni się od najnowszej") : t("Zmiany od ostatniej wersji")}</h2>
            {#if link.import_missing}
              <p class="error">{t("Na tym komputerze nie ma importu z TIA Portal, więc nie trafi on na GitHub.")}</p>
            {/if}
            {#if drafts}
              <div class="drafts" role="status">
                <p>{t("W edytorze są zmiany bloków, których nie ma jeszcze w projekcie, więc tu ich nie widać.")}</p>
                <Button kind="primary" disabled={busy} onclick={() => void takeDrafts()}><Icon name="save" size={16} /> {t("Zapisz bloki i pokaż zmiany")}</Button>
              </div>
            {/if}
            {#if changes.length}
              <ChangeList {changes} />
              {#if link.last}
                {@const last = link.last.id}
                <div><Button kind="primary" onclick={() => void comparison.show(last, "now")}><Icon name="compare" size={16} /> {t("Pokaż zmiany graficznie")}</Button></div>
              {/if}
              <Field label={t("Co się zmieniło")} hint={t("Puste pole wypełni się samo: {0}", github.suggested)}>
                {#snippet children(id, describedby)}
                  <textarea {id} rows="2" maxlength="5000" aria-describedby={describedby} disabled={!account} bind:value={message}></textarea>
                {/snippet}
              </Field>
            {:else}
              <p>{t("Brak zmian. Projekt jest taki jak w ostatniej wersji.")}</p>
            {/if}
            <div class="row">
              {#if changes.length}
                <Button kind="primary" disabled={busy || !account} onclick={() => void save(true)}><Icon name="upload" size={16} /> {t("Zapisz wersję i wyślij")}</Button>
                <Button disabled={busy || !account} onclick={() => void save(false)}>{t("Tylko zapisz wersję")}</Button>
              {:else if link.ahead}
                <Button kind="primary" disabled={busy || !account} onclick={() => void github.send()}><Icon name="upload" size={16} /> {t("Wyślij wersje: {0}", link.ahead)}</Button>
              {/if}
              {#if link.behind}
                <Button kind={changes.length || link.ahead ? undefined : "primary"} disabled={busy || !account} onclick={() => void github.pull()}><Icon name="download" size={16} /> {t("Pobierz wersje: {0}", link.behind)}</Button>
              {/if}
            </div>
          </section>
          <History />
        </div>
        {#if account}
          <details class="another" bind:open={another}>
            <summary><h2>{t("Otwórz inny projekt z GitHuba")}</h2></summary>
            {#if another}<Repositories canConnect={false} />{/if}
          </details>
        {/if}
      {:else if account}
        {#if plc.activeProjectId}<Publish />{/if}
        <Repositories canConnect={!!plc.activeProjectId} />
      {/if}
    {/if}
  </div>
</div>
{/if}

<style>
  .drafts {
    display: grid;
    gap: 8px;
    justify-items: start;
    margin-bottom: 12px;
    padding: 10px 12px;
    border-left: 4px solid var(--amber);
    background: var(--amber-soft);
  }
  .drafts p {
    margin: 0;
  }
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg-editor);
  }
  .content {
    display: grid;
    align-content: start;
    gap: 24px;
    flex: 1;
    min-height: 0;
    padding: 16px 18px 32px;
    overflow: auto;
    container-type: inline-size;
  }
  .content :global(h2) {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }
  .content p {
    margin: 0;
  }
  .says:empty {
    display: none;
  }
  .says p,
  .error {
    padding: 9px 12px;
    border-left: 4px solid var(--accent);
    background: var(--bg-card);
  }
  .says .note {
    border-left-color: var(--green);
  }
  .says .error,
  .error {
    border-left-color: var(--red);
    background: var(--red-soft);
  }
  .columns {
    display: grid;
    gap: 32px;
  }
  @container (min-width: 860px) {
    .columns {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    }
  }
  section {
    display: grid;
    align-content: start;
    gap: 12px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .another summary {
    cursor: pointer;
  }
  .another summary h2 {
    display: inline;
  }
  textarea {
    resize: vertical;
    font-family: inherit;
  }
</style>
