<script lang="ts">
  /** How a transfer ended, and what can be done next. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "./tia.svelte";
  import TiaFindings from "./TiaFindings.svelte";

  const r = $derived(tia.result);
  const count = (action: string) => r?.objects.filter((o) => o.action === action).length ?? 0;
</script>

{#if r}
  <section class="card result" class:bad={r.errors > 0}>
    <div class="top">
      <span class="sign"><Icon name={r.errors ? "warning" : "check"} size={24} /></span>
      <div>
        <h2>{r.errors ? t("Przeniesiono, ale TIA Portal zgłasza błędy") : t("Gotowe. Program jest w TIA Portal")}</h2>
        <p class="muted">{t("Projekt")} <strong>{r.project}</strong>{t(", sterownik {0}", r.cpu)}</p>
      </div>
    </div>
    <div class="numbers">
      <span><strong>{count("created")}</strong> {t("utworzono")}</span>
      <span><strong>{count("replaced")}</strong> {t("zastąpiono")}</span>
      <span><strong>{count("unchanged")}</strong> {t("bez zmian")}</span>
      <span class:wrong={r.errors > 0}><strong>{r.errors}</strong> {t("błędów kompilacji")}</span>
      {#if r.verified?.equal !== undefined}
        <span class:wrong={!!r.verified.different?.length}>
          <strong>{r.verified.equal}</strong> {t("sieci zgodnych po odczycie")}
        </span>
      {/if}
    </div>
    {#if r.path}
      <p>{t("Plik projektu:")} <code>{r.path}</code></p>
    {:else if r.errors}
      <p class="notice">{t("Projekt w TIA Portal nie został zapisany. Popraw tam błędy albo cofnij cały import: to w TIA Portal jedna czynność, więc wystarczy jedno Cofnij (Ctrl+Z).")}</p>
    {:else if !r.saved}
      <p class="notice">{t("Projekt w TIA Portal nie jest jeszcze zapisany. Zapisz go tam (Ctrl+S).")}</p>
    {/if}
    {#if r.verified?.different?.length}
      <p class="notice">{t("Po odczycie z TIA Portal inne są: {0}", r.verified.different.join("; "))}</p>
    {/if}
    <TiaFindings list={r.messages.map((m) => ({ level: m.level, at: m.path, message: m.text }))} />
    <div class="row">
      {#if r.path}
        <Button kind="primary" disabled={!!tia.busy} onclick={() => tia.sideBySide(true)}>
          <Icon name="maximize" size={16} /> {t("Otwórz w TIA Portal obok aplikacji")}
        </Button>
        <Button disabled={!!tia.busy} onclick={() => tia.showFolder()}>
          <Icon name="folder-open" size={16} /> {t("Pokaż w folderze")}
        </Button>
      {:else if tia.session?.withWindow}
        <Button kind="primary" disabled={!!tia.busy} onclick={() => tia.sideBySide(false)}>
          <Icon name="maximize" size={16} /> {t("Pokaż TIA Portal obok aplikacji")}
        </Button>
      {/if}
      <Button onclick={() => plc.setView("ladder")}>{t("Zobacz program")}</Button>
      <Button disabled={!!tia.busy} onclick={() => tia.open("home")}>{t("Zakończ")}</Button>
    </div>
  </section>
{/if}

<style>
  .result {
    border-color: var(--green);
  }
  .result.bad {
    border-color: var(--red);
  }
  .top {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .sign {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: var(--green-soft);
    color: var(--green-text);
  }
  .bad .sign {
    background: var(--red-soft);
    color: var(--red-text);
  }
  .top h2 {
    font-size: 16px;
  }
  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .numbers span {
    padding: 6px 12px;
    background: var(--bg-card);
    border: 1px solid var(--tia-border);
  }
  .numbers .wrong {
    border-color: var(--red);
    color: var(--red-text);
  }
</style>
