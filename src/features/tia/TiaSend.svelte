<script lang="ts">
  /** From here to TIA Portal: first the plan, then the consent, then the transfer. */
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "../../shared/stores/tia.svelte";
  import TiaFindings from "./TiaFindings.svelte";

  let { onDone }: { onDone: (note: string) => Promise<void> } = $props();

  let save = $state(false);
  let accepted = $state(false);
  const busy = $derived(!!tia.busy);
  const steps = $derived(tia.preview?.steps ?? []);
  const replaced = $derived(steps.filter((s) => s.action === "replace"));
  const changes = $derived(steps.filter((s) => s.action !== "keep"));
  const kept = $derived(steps.length - changes.length);
  const canSend = $derived(
    !busy && !!tia.preview?.ready && changes.length > 0 && (replaced.length === 0 || accepted),
  );
  const ACTIONS = { create: "utworzy", replace: "zastąpi", keep: "bez zmian" };
  const KINDS: Record<string, string> = { tag: "Tag", IDB: "DB instancji" };

  async function plan() {
    accepted = false;
    await tia.plan(plc.tiaProject());
  }

  /** The old blocks have errors, and the user can do without them. */
  async function sendWithoutCopy() {
    await tia.plan(plc.tiaProject());
    if (tia.preview?.ready) await send(false);
  }

  async function send(keepOld = true) {
    if (!(await tia.send(plc.tiaProject(), save, keepOld))) return;
    const r = tia.result;
    await onDone(`Przeniesiono do ${r?.project} / ${r?.cpu}, błędy kompilacji: ${r?.errors}`);
    if (tia.beside) await tia.sideBySide(false);
  }
</script>

{#if tia.target && !tia.result}
  <section class="card">
    <h2><span class="number">2</span> Plan zmian</h2>
    {#if tia.noCopy}
      <div class="notice">
        <span>Starego bloku nie da się skopiować, bo ma błędy. Nowy program może go zastąpić, ale stary przepadnie.</span>
        <button type="button" class="tia-btn" disabled={busy} onclick={sendWithoutCopy}>Zastąp bez kopii</button>
      </div>
    {/if}
    {#if !tia.preview}
      <p>Najpierw sprawdzę, co jest w TIA Portal, i pokażę dokładnie, co się zmieni. To jeszcze nic nie zapisuje.</p>
      <div class="row">
        <button type="button" class="tia-btn tia-btn-primary big" disabled={busy} onclick={plan}>
          <Icon name="search" size={14} /> Pokaż plan zmian
        </button>
      </div>
    {:else}
      <TiaFindings list={tia.preview.findings} />
      {#if changes.length}
        <div class="scroll">
          <table class="tia-table">
            <thead><tr><th style="width:110px">Rodzaj</th><th>Nazwa</th><th style="width:120px">Transfer</th><th>Szczegóły</th></tr></thead>
            <tbody>
              {#each changes as step (step.kind + step.name)}
                <tr>
                  <td>{KINDS[step.kind] ?? step.kind}</td>
                  <td>{step.name}</td>
                  <td><span class="tia-badge {step.action === 'replace' ? 'warn' : 'run'}">{ACTIONS[step.action]}</span></td>
                  <td>{step.detail}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      <p class="muted">Bez zmian zostanie: {kept}.</p>
      {#if !tia.preview.ready}
        <p class="fault-banner">Usuń błędy z listy i pokaż plan jeszcze raz.</p>
        <div class="row"><button type="button" class="tia-btn" disabled={busy} onclick={plan}>Pokaż plan ponownie</button></div>
      {:else if !changes.length}
        <p class="good-note">W TIA Portal jest już dokładnie ten program. Nie ma nic do przeniesienia.</p>
      {:else}
        {#if replaced.length}
          <label class="check">
            <input type="checkbox" bind:checked={accepted} />
            <span>
              Zgadzam się zastąpić w TIA Portal: {replaced.map((s) => s.name).join(", ")}. Kopie starych bloków
              zostaną zapisane na dysku.
            </span>
          </label>
        {/if}
        <label class="check">
          <input type="checkbox" bind:checked={save} />
          <span>Zapisz projekt w TIA Portal, jeśli skompiluje się bez błędów</span>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={tia.beside} />
          <span>Po zakończeniu ustaw TIA Portal obok aplikacji</span>
        </label>
        <div class="row">
          <button type="button" class="tia-btn tia-btn-primary big" disabled={!canSend} onclick={() => send()}>
            <Icon name="upload" size={14} /> Przenieś do TIA Portal
          </button>
        </div>
      {/if}
    {/if}
  </section>
{/if}
