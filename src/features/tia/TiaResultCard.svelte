<script lang="ts">
  /** How a transfer ended, and what can be done next. */
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "../../shared/stores/tia.svelte";
  import TiaFindings from "./TiaFindings.svelte";

  const r = $derived(tia.result);
  const count = (action: string) => r?.objects.filter((o) => o.action === action).length ?? 0;
</script>

{#if r}
  <section class="card result" class:bad={r.errors > 0}>
    <div class="top">
      <span class="sign"><Icon name={r.errors ? "warning" : "check"} size={22} /></span>
      <div>
        <h2>{r.errors ? "Przeniesiono, ale TIA Portal zgłasza błędy" : "Gotowe. Program jest w TIA Portal"}</h2>
        <p class="muted">Projekt <strong>{r.project}</strong>, sterownik {r.cpu}</p>
      </div>
    </div>
    <div class="numbers">
      <span><strong>{count("created")}</strong> utworzono</span>
      <span><strong>{count("replaced")}</strong> zastąpiono</span>
      <span><strong>{count("unchanged")}</strong> bez zmian</span>
      <span class:wrong={r.errors > 0}><strong>{r.errors}</strong> błędów kompilacji</span>
      {#if r.verified?.equal !== undefined}
        <span class:wrong={!!r.verified.different?.length}>
          <strong>{r.verified.equal}</strong> sieci zgodnych po odczycie
        </span>
      {/if}
    </div>
    {#if r.path}
      <p>Plik projektu: <code>{r.path}</code></p>
    {:else if !r.saved}
      <p class="notice">Projekt w TIA Portal nie jest jeszcze zapisany. Zapisz go tam (Ctrl+S).</p>
    {/if}
    {#if r.verified?.different?.length}
      <p class="notice">Po odczycie z TIA Portal inne są: {r.verified.different.join("; ")}</p>
    {/if}
    <TiaFindings list={r.messages.map((m) => ({ level: m.level, at: m.path, message: m.text }))} />
    <div class="row">
      {#if r.path}
        <button type="button" class="tia-btn tia-btn-primary" disabled={!!tia.busy} onclick={() => tia.sideBySide(true)}>
          <Icon name="maximize" size={13} /> Otwórz w TIA Portal obok aplikacji
        </button>
        <button type="button" class="tia-btn" disabled={!!tia.busy} onclick={() => tia.showFolder()}>
          <Icon name="folder-open" size={13} /> Pokaż w folderze
        </button>
      {:else if tia.session?.withWindow}
        <button type="button" class="tia-btn tia-btn-primary" disabled={!!tia.busy} onclick={() => tia.sideBySide(false)}>
          <Icon name="maximize" size={13} /> Pokaż TIA Portal obok aplikacji
        </button>
      {/if}
      <button type="button" class="tia-btn" onclick={() => plc.setView("ladder")}>Zobacz program</button>
      <button type="button" class="tia-btn" disabled={!!tia.busy} onclick={() => tia.open("home")}>Zakończ</button>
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
    font-size: 15px;
  }
  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .numbers span {
    padding: 6px 12px;
    border-radius: 6px;
    background: var(--bg-card);
    border: 1px solid var(--tia-border);
  }
  .numbers .wrong {
    border-color: var(--red);
    color: var(--red-text);
  }
</style>
