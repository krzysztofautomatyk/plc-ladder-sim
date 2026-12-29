<script lang="ts">
  /** The project and the CPU in TIA Portal that a transfer is about. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { tia } from "./tia.svelte";

  const busy = $derived(!!tia.busy);
  const sessions = $derived((tia.status?.sessions ?? []).filter((s) => s.project));
  const fileName = (path: string) => (path.split(/[\\/]/).pop() || path).replace(/\.ap\d+\w*$/i, "");
</script>

<section class="card">
  <h2><span class="number">1</span> {t("Projekt w TIA Portal")}</h2>
  {#if tia.status && !sessions.length}
    <div class="empty">
      <p>{t("Nie widzę otwartego projektu. Otwórz projekt w TIA Portal, a potem kliknij „Szukaj ponownie”.")}</p>
      <button type="button" class="tia-btn tia-btn-primary" disabled={busy} onclick={() => tia.refresh()}>
        <Icon name="refresh" size={13} /> {t("Szukaj ponownie")}
      </button>
    </div>
  {/if}
  {#each sessions as session (session.processId)}
    {@const active = tia.session?.processId === session.processId}
    <div class="session" class:active>
      <Icon name={active ? "check" : "folder"} size={16} />
      <span class="grow">
        <strong>{fileName(session.project)}</strong>
        <span class="muted">{t("TIA Portal V{0} · {1}", session.version, session.project)}</span>
      </span>
      {#if active}
        <button type="button" class="tia-btn" disabled={busy} onclick={() => tia.disconnect()}>{t("Zmień")}</button>
      {:else}
        <button type="button" class="tia-btn tia-btn-primary" disabled={busy} onclick={() => tia.connect(session)}
          >{t("Wybierz")}</button
        >
      {/if}
    </div>
  {/each}
  {#if tia.project && tia.project.cpus.length !== 1}
    <label class="cpu">
      {tia.project.cpus.length ? t("Sterownik (CPU)") : t("W tym projekcie nie ma CPU S7-1200/1500.")}
      {#if tia.project.cpus.length}
        <select value={tia.cpu} disabled={busy} onchange={(e) => tia.choose(e.currentTarget.value)}>
          <option value="" disabled>{t("wybierz CPU")}</option>
          {#each tia.project.cpus as cpu (cpu.name)}
            <option value={cpu.name}>{cpu.name} — {cpu.type || cpu.order}</option>
          {/each}
        </select>
      {/if}
    </label>
  {:else if tia.project}
    <p class="muted">{t("CPU:")} <strong>{tia.cpu}</strong> — {tia.project.cpus[0]?.type}</p>
  {/if}
</section>

<style>
  .session {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border: 1px solid var(--tia-border);
    border-radius: 8px;
    background: var(--bg-card);
  }
  .session.active {
    border-color: var(--green);
  }
  .grow {
    flex: 1;
    min-width: 0;
    display: grid;
    overflow-wrap: anywhere;
  }
  .cpu {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .empty {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
</style>
