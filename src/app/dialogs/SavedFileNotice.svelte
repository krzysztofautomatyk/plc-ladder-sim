<script lang="ts">
  /** Says where an export went, and shows it in the file manager. */
  import Button from "../../shared/components/Button.svelte";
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
      <Button kind="primary" onclick={show}>{t("Pokaż w folderze")}</Button>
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
    box-shadow: var(--shadow-lg);
    font-size: 14px;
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
    font-size: 20px;
    cursor: pointer;
  }
</style>
