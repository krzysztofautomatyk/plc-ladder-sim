<script lang="ts">
  /** Both ways: shows what is different, asks where both sides have changed. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "./tia.svelte";
  import type { TiaRow, TiaSide } from "../../shared/types";
  import TiaFindings from "./TiaFindings.svelte";

  let save = $state(false);
  const busy = $derived(!!tia.busy);
  const rows = $derived(tia.differences?.rows ?? []);
  const different = $derived(rows.filter((r) => r.state !== "same"));
  const changed = $derived(rows.filter((r) => r.state === "changed"));
  const count = (state: TiaRow["state"]) => rows.filter((r) => r.state === state).length;
  const canSync = $derived(
    !busy && different.length > 0 && !tia.undecided.length && !tia.differences?.uncompiled,
  );
  /** Something comes from TIA Portal, so the program here will change. */
  const incoming = $derived(different.some((r) => r.state === "only_tia" || tia.choices[r.key] === "tia"));

  const choose = (row: TiaRow, side: TiaSide) => (tia.choices = { ...tia.choices, [row.key]: side });

  async function synchronize() {
    const takes = incoming;
    const both = await tia.synchronize(plc.tiaProject(), save);
    if (!both) return;
    if (takes) {
      const error = await plc.replaceFromTia(both);
      if (error) {
        tia.error = t("TIA Portal ma już wspólną wersję, ale tutaj nie udało się jej otworzyć: {0}", error);
        tia.note("error", tia.error);
        return;
      }
      tia.note("ok", t("Program w aplikacji ma wspólną wersję. Poprzedni stan jest na liście projektów"));
    }
    tia.note("ok", t("Obie strony są takie same"));
    if (tia.beside) await tia.sideBySide(false);
  }
</script>

{#if tia.target && !tia.result}
  <section class="card">
    <h2><span class="number">2</span> {t("Porównanie")}</h2>
    {#if !tia.differences}
      <p>
        {t("Porównam „{0}” z programem {1} blok po bloku. Zobaczysz różnice i sam zdecydujesz, która wersja zostaje. To jeszcze nic nie zmienia.", plc.projectName, tia.cpu)}
      </p>
      <div class="row">
        <button type="button" class="tia-btn tia-btn-primary big" disabled={busy} onclick={() => tia.compare(plc.tiaProject())}>
          <Icon name="swap" size={14} /> {t("Porównaj")}
        </button>
      </div>
    {:else}
      <div class="numbers">
        <span class="same"><strong>{count("same")}</strong> {t("takich samych")}</span>
        <span class:hot={changed.length > 0}><strong>{changed.length}</strong> {t("różnych")}</span>
        <span><strong>{count("only_here")}</strong> {t("tylko tutaj")}</span>
        <span><strong>{count("only_tia")}</strong> {t("tylko w TIA Portal")}</span>
      </div>
      <TiaFindings list={tia.differences.findings} />
      {#if tia.differences.uncompiled}
        <p class="notice">
          {t("Program w TIA Portal nie jest skompilowany, więc nie widzę go w całości.")}
          <button type="button" class="tia-btn" disabled={busy} onclick={() => tia.compare(plc.tiaProject(), true)}
            >{t("Skompiluj w TIA Portal i porównaj ponownie")}</button
          >
        </p>
      {:else if !different.length}
        <p class="good-note">{t("Obie strony są takie same. Nie ma czego synchronizować.")}</p>
      {:else}
        {#if changed.length > 1}
          <div class="row">
            <span>{t("We wszystkich różnych zostaw:")}</span>
            <button type="button" class="tia-btn" disabled={busy} onclick={() => tia.chooseAll("here")}>{t("wersję z aplikacji")}</button>
            <button type="button" class="tia-btn" disabled={busy} onclick={() => tia.chooseAll("tia")}>{t("wersję z TIA Portal")}</button>
          </div>
        {/if}
        <div class="scroll">
          <table class="tia-table">
            <thead><tr><th style="width:60px"></th><th>{t("Nazwa")}</th><th>{t("W aplikacji")}</th><th>{t("W TIA Portal")}</th><th style="width:230px">{t("Co zrobić")}</th></tr></thead>
            <tbody>
              {#each different as row (row.key)}
                <tr>
                  <td>{row.kind === "tag" ? t("Tag") : row.kind}</td>
                  <td><strong>{row.name}</strong></td>
                  <td>{row.here.replace("networks", "sieci").replace("calls", "wywołania") || "—"}</td>
                  <td>{row.tia.replace("networks", "sieci").replace("calls", "wywołania") || "—"}</td>
                  <td>
                    {#if row.state === "changed"}
                      <span class="pick" role="group" aria-label={t("Wersja: {0}", row.name)}>
                        {#each [["here", t("Aplikacja")], ["tia", "TIA Portal"]] as const as [side, label] (side)}
                          <button
                            type="button"
                            class:on={tia.choices[row.key] === side}
                            aria-pressed={tia.choices[row.key] === side}
                            disabled={busy}
                            onclick={() => choose(row, side)}>{label}</button
                          >
                        {/each}
                      </span>
                    {:else}
                      <span class="tia-badge run">{row.state === "only_here" ? t("→ dodam w TIA Portal") : t("← dodam w aplikacji")}</span>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="muted">{t("Synchronizacja niczego nie usuwa. To, co jest tylko po jednej stronie, pojawi się po drugiej.")}</p>
        <label class="check">
          <input type="checkbox" bind:checked={save} />
          <span>{t("Zapisz projekt w TIA Portal, jeśli skompiluje się bez błędów")}</span>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={tia.beside} />
          <span>{t("Po zakończeniu ustaw TIA Portal obok aplikacji")}</span>
        </label>
        <div class="row">
          <button type="button" class="tia-btn tia-btn-primary big" disabled={!canSync} onclick={synchronize}>
            <Icon name="swap" size={14} /> {t("Synchronizuj")}
          </button>
          {#if tia.undecided.length}
            <span class="muted">{t("Wybierz wersję: {0}", tia.undecided.map((r) => r.name).join(", "))}</span>
          {/if}
        </div>
      {/if}
    {/if}
  </section>
{/if}

<style>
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
  .numbers .same {
    border-color: var(--green);
  }
  .numbers .hot {
    border-color: var(--amber);
  }
  .pick {
    display: inline-flex;
    border: 1px solid var(--tia-border);
    border-radius: 6px;
    overflow: hidden;
  }
  .pick button {
    border: 0;
    padding: 5px 12px;
    background: var(--bg-card);
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .pick button + button {
    border-left: 1px solid var(--tia-border);
  }
  .pick button.on {
    background: var(--accent);
    color: #fff;
    font-weight: 600;
  }
</style>
