<script lang="ts">
  /** Changed blocks of an import: which ones, what will happen, the consent, the transfer. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { review, tiaSides } from "../step7/session/review.svelte";
  import { sessions } from "../step7/session/sessions.svelte";
  import { blocks } from "./blocks.svelte";
  import { tia } from "./tia.svelte";
  import TiaFindings from "./TiaFindings.svelte";
  import TiaSteps from "./TiaSteps.svelte";

  let save = $state(false);
  let accepted = $state(false);
  const busy = $derived(!!tia.busy || sessions.busy);
  const known = $derived(!tia.cpu || !!mirror.index?.cpus.some((c) => c.name === tia.cpu));
  const steps = $derived(tia.preview?.steps ?? []);
  const changes = $derived(steps.filter((s) => s.action !== "keep"));
  const replaced = $derived(steps.filter((s) => s.action === "replace"));
  const canSend = $derived(!busy && !!tia.preview?.ready && steps.length > 0 && (replaced.length === 0 || accepted));

  async function plan() {
    accepted = false;
    await blocks.plan();
  }
  async function send(keepOld = true) {
    if ((await blocks.send(save, keepOld)) && tia.beside) await tia.sideBySide(false);
  }
  /** The old blocks have errors, and the user can do without them. */
  async function sendWithoutCopy() {
    await blocks.plan();
    if (tia.preview?.ready) await send(false);
  }
</script>

{#if !tia.result}
  <section class="card">
    <h2><span class="number">2</span> {t("Zmienione bloki")}</h2>
    {#if !mirror.index}
      <p>{t("Ten projekt nie ma importu z TIA Portal. Najpierw zaimportuj cały projekt.")}</p>
    {:else if !known}
      <p class="notice">{t("W imporcie nie ma sterownika {0}. Wybierz projekt, z którego pochodzi import, albo jego kopię.", tia.cpu)}</p>
    {:else if !blocks.changed.length}
      <p class="good-note">{t("Żaden blok nie jest zmieniony. Nie ma nic do wysłania.")}</p>
    {:else}
      <div class="scroll">
        <table class="tia-table">
          <thead><tr><th style:width="40px"></th><th style:width="110px">{t("Rodzaj")}</th><th>{t("Nazwa")}</th><th style:width="110px">{t("Język")}</th><th>{t("Szczegóły")}</th></tr></thead>
          <tbody>
            {#each blocks.changed as item (item.id)}
              <tr>
                <td><input type="checkbox" aria-label={item.name} checked={blocks.goes(item)} disabled={busy || !blocks.can(item)} onchange={() => blocks.toggle(item.name)} /></td>
                <td>{item.kind === "type" ? "UDT" : item.kind === "tags" ? t("Tagi") : item.class}</td>
                <td>{item.name}</td>
                <td>{item.language ?? ""}</td>
                <td><Button onclick={async () => void review.show({ name: item.name, title: t("Zmiany w bloku „{0}” względem TIA Portal", item.name), ...(await tiaSides(item)) })}>{t("Pokaż zmiany…")}</Button> {blocks.can(item) ? "" : item.kind === "tags" ? t("Tagi przepisz w TIA Portal ręcznie: aplikacja ich tam nie wysyła.") : t("Typ danych przenieś przez „Źródło dla TIA…” w menu „Więcej” tego typu.")}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="muted">{t("Pracuj na kopii projektu. Do sterownika nic nie jest wgrywane.")}</p>
      {#if tia.noCopy}
        <div class="notice">
          <span>{t("Starego bloku nie da się skopiować, bo ma błędy. Nowy program może go zastąpić, ale stary przepadnie.")}</span>
          <Button disabled={busy} onclick={sendWithoutCopy}>{t("Zastąp bez kopii")}</Button>
        </div>
      {/if}
      {#if tia.target && !tia.preview}
        <div class="row">
          <Button kind="primary" class="big" disabled={busy || !blocks.chosen.length} onclick={plan}><Icon name="search" size={16} /> {t("Pokaż plan zmian")}</Button>
        </div>
      {/if}
    {/if}
  </section>
  {#if tia.preview}
    <section class="card">
      <h2><span class="number">3</span> {t("Plan zmian")}</h2>
      <TiaFindings list={tia.preview.findings} />
      {#if steps.length}<TiaSteps list={steps} />{/if}
      {#if !tia.preview.ready}
        <p class="fault-banner">{t("Usuń błędy z listy i pokaż plan jeszcze raz.")}</p>
        <div class="row"><Button disabled={busy} onclick={plan}>{t("Pokaż plan ponownie")}</Button></div>
      {:else}
        {#if replaced.length}
          <label class="check">
            <input type="checkbox" bind:checked={accepted} />
            <span>{t("Zgadzam się zastąpić w TIA Portal: {0}. Kopie starych bloków zostaną zapisane na dysku.", replaced.map((s) => s.name).join(", "))}</span>
          </label>
        {/if}
        {#if changes.length}
          <label class="check">
            <input type="checkbox" bind:checked={save} />
            <span>{t("Zapisz projekt w TIA Portal, jeśli skompiluje się bez błędów")}</span>
          </label>
        {:else}
          <p class="good-note">{t("TIA Portal ma już te same bloki. Oznaczę je tutaj jako zgodne.")}</p>
        {/if}
        <label class="check">
          <input type="checkbox" bind:checked={tia.beside} />
          <span>{t("Po zakończeniu ustaw TIA Portal obok aplikacji")}</span>
        </label>
        <div class="row">
          <Button kind="primary" class="big" disabled={!canSend} onclick={() => send()}><Icon name="upload" size={16} /> {changes.length ? t("Przenieś do TIA Portal") : t("Oznacz jako zgodne")}</Button>
        </div>
      {/if}
    </section>
  {/if}
{/if}
