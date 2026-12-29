<script lang="ts">
  /** From here to TIA Portal: first the plan, then the consent, then the transfer. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "./tia.svelte";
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
  const ACTIONS = { create: "utworzy", replace: t("zastąpi"), keep: t("bez zmian") };
  const KINDS: Record<string, string> = { tag: "Tag", IDB: t("DB instancji") };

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
    await onDone(t("Przeniesiono do {0} / {1}, błędy kompilacji: {2}", r?.project, r?.cpu, r?.errors));
    if (tia.beside) await tia.sideBySide(false);
  }
</script>

{#if tia.target && !tia.result}
  <section class="card">
    <h2><span class="number">2</span> {t("Plan zmian")}</h2>
    {#if tia.noCopy}
      <div class="notice">
        <span>{t("Starego bloku nie da się skopiować, bo ma błędy. Nowy program może go zastąpić, ale stary przepadnie.")}</span>
        <button type="button" class="tia-btn" disabled={busy} onclick={sendWithoutCopy}>{t("Zastąp bez kopii")}</button>
      </div>
    {/if}
    {#if !tia.preview}
      <p>{t("Najpierw sprawdzę, co jest w TIA Portal, i pokażę dokładnie, co się zmieni. To jeszcze nic nie zapisuje.")}</p>
      <div class="row">
        <button type="button" class="tia-btn tia-btn-primary big" disabled={busy} onclick={plan}>
          <Icon name="search" size={14} /> {t("Pokaż plan zmian")}
        </button>
      </div>
    {:else}
      <TiaFindings list={tia.preview.findings} />
      {#if changes.length}
        <div class="scroll">
          <table class="tia-table">
            <thead><tr><th style="width:110px">{t("Rodzaj")}</th><th>{t("Nazwa")}</th><th style="width:120px">{t("Transfer")}</th><th>{t("Szczegóły")}</th></tr></thead>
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
      <p class="muted">{t("Bez zmian zostanie: {0}.", kept)}</p>
      {#if !tia.preview.ready}
        <p class="fault-banner">{t("Usuń błędy z listy i pokaż plan jeszcze raz.")}</p>
        <div class="row"><button type="button" class="tia-btn" disabled={busy} onclick={plan}>{t("Pokaż plan ponownie")}</button></div>
      {:else if !changes.length}
        <p class="good-note">{t("W TIA Portal jest już dokładnie ten program. Nie ma nic do przeniesienia.")}</p>
      {:else}
        {#if replaced.length}
          <label class="check">
            <input type="checkbox" bind:checked={accepted} />
            <span>
              {t("Zgadzam się zastąpić w TIA Portal: {0}. Kopie starych bloków zostaną zapisane na dysku.", replaced.map((s) => s.name).join(", "))}
            </span>
          </label>
        {/if}
        <label class="check">
          <input type="checkbox" bind:checked={save} />
          <span>{t("Zapisz projekt w TIA Portal, jeśli skompiluje się bez błędów")}</span>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={tia.beside} />
          <span>{t("Po zakończeniu ustaw TIA Portal obok aplikacji")}</span>
        </label>
        <div class="row">
          <button type="button" class="tia-btn tia-btn-primary big" disabled={!canSend} onclick={() => send()}>
            <Icon name="upload" size={14} /> {t("Przenieś do TIA Portal")}
          </button>
        </div>
      {/if}
    {/if}
  </section>
{/if}
