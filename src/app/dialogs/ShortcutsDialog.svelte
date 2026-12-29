<script lang="ts">
  /** The shortcuts of the window, for each system apart. A click on the keys waits for the new ones. */
  import Button from "../../shared/components/Button.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import Tabs from "../../shared/components/Tabs.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { comboOf, refused, writeCombo, type CommandId } from "../../shared/lib/keymap";
  import { OS, type Os } from "../../shared/lib/keys";
  import { keymap, SYSTEMS } from "../../shared/stores/keymap.svelte";
  import { command, COMMAND_IDS } from "../shell/commands";

  let { onClose }: { onClose: () => void } = $props();

  const NAMES: Record<Os, string> = { mac: "macOS", windows: "Windows", linux: "Linux" };
  let os = $state<Os>(OS);
  /** The command that waits for its new keys. */
  let waiting = $state<CommandId | null>(null);
  let problem = $state("");

  function stopWaiting() {
    waiting = null;
    problem = "";
  }

  function key(e: KeyboardEvent, id: CommandId) {
    if (waiting !== id) return;
    // Everything is a key to choose now, also Tab and Enter; only Escape leaves.
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return stopWaiting();
    const combo = comboOf(e);
    if (!combo || e.repeat) return;
    const shown = writeCombo(combo, os);
    const why = refused(combo, os);
    const owner = keymap.owner(combo, os);
    if (why === "modifier") problem = t("{0} wpisuje tekst. Dodaj Ctrl, Alt lub ⌘ albo użyj klawisza F1–F24.", shown);
    else if (why) problem = t("{0} jest zajęty przez system albo edytor.", shown);
    else if (owner && owner !== id) problem = t("{0} ma już polecenie „{1}”. Najpierw zmień lub usuń tamten skrót.", shown, command(owner).name);
    else {
      keymap.set(id, combo, os);
      stopWaiting();
    }
  }
</script>

<Dialog title={t("Skróty klawiszowe")} subtitle={t("Każdy system ma własny zestaw. Działa ten dla systemu, w którym pracuje aplikacja.")} width={680} {onClose}>
  <Tabs
    tabs={SYSTEMS.map((id) => ({ id, label: id === OS ? t("{0} (ten komputer)", NAMES[id]) : NAMES[id] }))}
    value={os}
    label={t("System")}
    onselect={(id) => {
      stopWaiting();
      os = id;
    }}
  />
  <table>
    <thead><tr><th>{t("Polecenie")}</th><th>{t("Skrót")}</th><th aria-label={t("Działania")}></th></tr></thead>
    <tbody>
      {#each COMMAND_IDS as id (id)}
        {@const { name, icon } = command(id)}
        {@const keys = keymap.hint(id, os)}
        <tr data-shortcut={id}>
          <td><Icon name={icon} size={16} /> {name}</td>
          <td>
            <button
              type="button"
              class="keys"
              class:waiting={waiting === id}
              aria-label={t("Zmień skrót: {0}", name)}
              title={t("Kliknij i naciśnij nowy skrót")}
              onclick={(e) => {
                // WebKit gives a clicked button no focus.
                e.currentTarget.focus();
                problem = "";
                waiting = id;
              }}
              onkeydown={(e) => key(e, id)}
              onblur={() => {
                if (waiting === id) stopWaiting();
              }}>{waiting === id ? t("Naciśnij klawisze…") : keys || t("brak")}</button
            >
          </td>
          <td class="acts">
            <button type="button" class="icon-btn" title={t("Usuń skrót")} aria-label={t("Usuń skrót: {0}", name)} disabled={!keys} onclick={() => keymap.set(id, "", os)}>
              <Icon name="x" size={16} />
            </button>
            <button
              type="button"
              class="icon-btn"
              title={t("Przywróć domyślny")}
              aria-label={t("Przywróć domyślny skrót: {0}", name)}
              disabled={!keymap.changed(id, os)}
              onclick={() => keymap.restore(id, os)}
            >
              <Icon name="undo" size={16} />
            </button>
          </td>
        </tr>
        {#if waiting === id}
          <tr class="note"><td colspan="3"><span role="status" class:problem>{problem || t("Esc anuluje. Skrót zapisuje się od razu.")}</span></td></tr>
        {/if}
      {/each}
    </tbody>
  </table>
  {#snippet footer()}
    <Button disabled={!keymap.anyChanged(os)} onclick={() => keymap.restoreAll(os)}>{t("Przywróć wszystkie dla {0}", NAMES[os])}</Button>
    <Button kind="primary" onclick={onClose}>{t("Zamknij")}</Button>
  {/snippet}
</Dialog>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }
  th {
    position: sticky;
    top: -8px;
    padding: 6px 8px;
    background: var(--cds-layer-accent-01);
    text-align: left;
    font-weight: 600;
  }
  td {
    padding: 2px 8px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .keys {
    min-width: 170px;
    min-height: 28px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    background: var(--bg-input);
    color: var(--text-strong);
    font-size: 14px;
    text-align: left;
  }
  .keys:hover {
    background: var(--bg-hover);
  }
  .keys.waiting {
    border-color: var(--cds-focus);
    outline: 1px solid var(--cds-focus);
  }
  .acts {
    width: 72px;
    white-space: nowrap;
    text-align: right;
  }
  .note td {
    padding: 6px 8px;
    color: var(--text-muted);
  }
  .note .problem {
    color: var(--red-text);
  }
</style>
