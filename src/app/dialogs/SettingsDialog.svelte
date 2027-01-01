<script lang="ts">
  /** Settings of the whole application. Every choice counts at once and is kept on this computer. */
  import Button from "../../shared/components/Button.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Field from "../../shared/components/Field.svelte";
  import { updates, type UpdatePolicy } from "../../features/updates/updates.svelte";
  import { language, t, type Language } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { AUTO_SAVE_SECONDS, RECOVERY_SECONDS, settings } from "../../shared/stores/settings.svelte";
  import type { ThemeMode } from "../../shared/types";
  import { shell } from "../shell/shell.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const every = (seconds: number) => (seconds < 60 ? t("co {0} s", seconds) : t("co {0} min", seconds / 60));
  const now = $derived(settings.now);
</script>

<Dialog title={t("Ustawienia aplikacji")} subtitle={t("Dotyczą wszystkich projektów na tym komputerze. Zmiana działa od razu.")} width={600} {onClose}>
  <div class="all" data-settings>
    <section>
      <h3>{t("Wygląd i język")}</h3>
      <Field label={t("Język")} beside>
        {#snippet children(id, note)}
          <select {id} aria-describedby={note} value={language.chosen} onchange={(e) => language.set(e.currentTarget.value as Language | "system")}>
            <option value="system">{t("Jak w systemie")}</option>
            <option value="pl">Polski</option>
            <option value="en">English</option>
          </select>
        {/snippet}
      </Field>
      <Field label={t("Theme")} beside>
        {#snippet children(id, note)}
          <select {id} aria-describedby={note} value={plc.theme} onchange={(e) => plc.setTheme(e.currentTarget.value as ThemeMode)}>
            <option value="system">{t("Jak w systemie")}</option>
            <option value="light">{t("Light theme")}</option>
            <option value="dark">{t("Dark theme")}</option>
          </select>
        {/snippet}
      </Field>
    </section>

    <section>
      <h3>{t("Zapis i odzyskiwanie")}</h3>
      <Field label={t("Auto Save")} hint={t("Zapisuje projekt. Bloki S7 trafiają do projektu i sterownika dopiero po „Zastosuj” albo „Zapisz”.")} beside>
        {#snippet children(id, note)}
          <select {id} aria-describedby={note} value={now.autoSave ? now.autoSaveSeconds : 0} onchange={(e) => {
            const seconds = Number(e.currentTarget.value);
            settings.change(seconds ? { autoSave: true, autoSaveSeconds: seconds } : { autoSave: false });
          }}>
            <option value={0}>{t("Wyłączony")}</option>
            {#each AUTO_SAVE_SECONDS as seconds (seconds)}<option value={seconds}>{every(seconds)}</option>{/each}
          </select>
        {/snippet}
      </Field>
      <Field label={t("Kopia robocza")} hint={t("Niezastosowane zmiany w blokach S7. Po awarii aplikacja zaproponuje ich odzyskanie.")} beside>
        {#snippet children(id, note)}
          <select {id} aria-describedby={note} value={now.recovery ? now.recoverySeconds : 0} onchange={(e) => {
            const seconds = Number(e.currentTarget.value);
            settings.change(seconds ? { recovery: true, recoverySeconds: seconds } : { recovery: false });
          }}>
            <option value={0}>{t("Wyłączona")}</option>
            {#each RECOVERY_SECONDS as seconds (seconds)}<option value={seconds}>{every(seconds)}</option>{/each}
          </select>
        {/snippet}
      </Field>
    </section>

    <section>
      <h3>{t("Aktualizacje i skróty")}</h3>
      <Field label={t("Aktualizacje")} beside>
        {#snippet children(id, note)}
          <select {id} aria-describedby={note} value={updates.settings.policy} onchange={(e) => updates.setPolicy(e.currentTarget.value as UpdatePolicy)}>
            <option value="notify">{t("Sprawdzaj i powiadamiaj")}</option>
            <option value="download">{t("Sprawdzaj i pobieraj")}</option>
            <option value="manual">{t("Tylko na żądanie")}</option>
          </select>
        {/snippet}
      </Field>
      <div><Button onclick={() => { onClose(); shell.shortcutsOpen = true; }}>{t("Skróty klawiszowe…")}</Button></div>
    </section>
  </div>
  {#snippet footer()}
    <Button kind="primary" onclick={onClose}>{t("Zamknij")}</Button>
  {/snippet}
</Dialog>

<style>
  .all,
  section {
    display: grid;
    gap: 12px;
  }
  .all {
    gap: 24px;
  }
  h3 {
    margin: 0;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--border-subtle);
    font-size: 14px;
    font-weight: 600;
  }
</style>
