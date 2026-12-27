<script lang="ts">
  /** Updates: what is new, download, install, and how often to ask. */
  import Dialog from "../../shared/components/Dialog.svelte";
  import { updates, type UpdatePolicy } from "./updates.svelte";

  const POLICIES: { id: UpdatePolicy; label: string }[] = [
    { id: "notify", label: "Sprawdzaj i powiadamiaj" },
    { id: "download", label: "Sprawdzaj i pobieraj" },
    { id: "manual", label: "Tylko na żądanie" },
  ];

  const info = $derived(updates.info);
  const step = $derived(updates.step);
  const percent = $derived(
    updates.total ? Math.min(100, Math.round((100 * updates.received) / updates.total)) : null,
  );
  const offered = $derived(!!info && (step === "available" || step === "downloading" || step === "ready"));
  const close = () => (updates.open = false);
</script>

<Dialog title="Aktualizacje" subtitle="Wydania z GitHub, przyjmowane tylko z ważnym podpisem" width={540} onClose={close}>
  <div class="body">
    <p role="status">
      {#if step === "checking"}
        Sprawdzanie…
      {:else if step === "current"}
        Masz najnowszą wersję.
      {:else if offered && info}
        Dostępna jest wersja <strong>{info.version}</strong> (teraz: {info.current_version}).
      {:else if step === "installing"}
        Instalowanie… Program uruchomi się ponownie.
      {:else}
        Jeszcze nie sprawdzono.
      {/if}
    </p>

    {#if offered && info?.notes}<pre>{info.notes}</pre>{/if}

    {#if step === "downloading"}
      <progress max="100" value={percent}></progress>
      <small>{percent === null ? "Pobieranie…" : `Pobrano ${percent}%`}</small>
    {:else if step === "ready"}
      <p class="warning">Instalacja zatrzyma symulację, serwer Modbus i MCP, a potem uruchomi program ponownie.</p>
    {/if}

    {#if updates.error}<p class="error" role="alert">{updates.error}</p>{/if}

    <label>
      Automatycznie
      <select value={updates.settings.policy} onchange={(e) => updates.setPolicy(e.currentTarget.value as UpdatePolicy)}>
        {#each POLICIES as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
      </select>
    </label>
  </div>

  {#snippet footer()}
    {#if step === "available" || step === "ready"}
      <button type="button" class="tia-btn" onclick={() => updates.skip()}>Pomiń tę wersję</button>
      <button type="button" class="tia-btn" onclick={() => updates.later()}>Przypomnij jutro</button>
    {/if}
    {#if step === "available"}
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => void updates.download()}>Pobierz</button>
    {:else if step === "ready"}
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => void updates.install()}
        >Zainstaluj i uruchom ponownie</button
      >
    {:else}
      <button
        type="button"
        class="tia-btn"
        disabled={step === "checking" || step === "downloading" || step === "installing"}
        onclick={() => void updates.check(true)}>Sprawdź teraz</button
      >
    {/if}
    <button type="button" class="tia-btn" onclick={close}>Zamknij</button>
  {/snippet}
</Dialog>

<style>
  .body {
    display: grid;
    gap: 12px;
  }
  p {
    margin: 0;
  }
  pre {
    margin: 0;
    max-height: 220px;
    overflow: auto;
    white-space: pre-wrap;
    font-size: 12px;
    background: var(--bg-card);
    padding: 8px 10px;
    user-select: text;
  }
  progress {
    width: 100%;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .warning {
    background: var(--amber-soft);
    border-left: 4px solid var(--tia-warn);
    padding: 9px 12px;
  }
  .error {
    color: var(--tia-fault);
  }
</style>
