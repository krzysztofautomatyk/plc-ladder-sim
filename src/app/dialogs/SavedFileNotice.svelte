<script lang="ts">
  /** Says where an export went, and shows it in the file manager. */
  import { t } from "../../shared/i18n/index.svelte";
  import { api } from "../../shared/ipc/api";
  import { savedFile } from "../../shared/stores/savedFile.svelte";

  async function show() {
    const res = await api.showSavedFile();
    if (!res.ok) savedFile.fail(savedFile.file?.name ?? "", res.error ?? "");
  }
</script>

{#if savedFile.file || savedFile.error}
  <div class="notice" class:bad={savedFile.error} role={savedFile.error ? "alert" : "status"}>
    {#if savedFile.file}
      <div>
        <strong>
          {savedFile.title || (savedFile.file.unchanged ? t("Ten plik jest już w Pobranych") : t("Zapisano w Pobranych"))}
        </strong>
        <span title={savedFile.file.path}>{savedFile.title ? savedFile.file.path : savedFile.file.name}</span>
      </div>
      <button type="button" class="tia-btn tia-btn-primary" onclick={show}>{t("Pokaż w folderze")}</button>
    {:else}
      <div><strong>{t("Nie zapisano pliku")}</strong><span>{savedFile.error}</span></div>
    {/if}
    <button type="button" class="close" aria-label={t("Zamknij")} onclick={() => savedFile.hide()}>×</button>
  </div>
{/if}

<style>
  .notice {
    position: fixed;
    right: 16px;
    bottom: 40px;
    z-index: 99000;
    max-width: min(520px, calc(100vw - 32px));
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    background: var(--bg-card);
    border: 1px solid var(--tia-online);
    border-left-width: 5px;
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.25);
    font-size: 12px;
  }
  .bad {
    border-color: var(--tia-fault);
  }
  div div {
    min-width: 0;
  }
  strong,
  span {
    display: block;
    overflow-wrap: anywhere;
  }
  button {
    white-space: nowrap;
  }
  .close {
    border: none;
    background: none;
    font-size: 18px;
    cursor: pointer;
  }
</style>
