<script lang="ts">
  /** What the canvas shows while the program has no network. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { ladder } from "../lib/ladderEditing.svelte";

  let { editable }: { editable: boolean } = $props();
</script>

<div class="empty">
  <div class="empty-card">
    <span class="empty-ico"><Icon name="layers" size={24} /></span>
    <h3>{t("Pusty program")}</h3>
    {#if editable}
      <p>{t("Dodaj sieć, a potem wstawiaj styki, cewki, timery i bloki z paska powyżej albo klawiszami 1–8.")}</p>
      <div class="empty-actions">
        <button type="button" class="tia-btn tia-btn-primary" onclick={() => ladder.addNetwork()}>
          <Icon name="plus" size={14} /> {t("Dodaj sieć")}
        </button>
        <button type="button" class="tia-btn" onclick={() => ladder.openDialog("templates")}>
          {t("Gotowe sieci…")}
        </button>
      </div>
    {:else}
      <p>{t("Brak sieci do symulacji. Przełącz na")} <strong>{t("Edycję")}</strong>{t(", aby dodać program.")}</p>
    {/if}
  </div>
</div>

<style>
  .empty {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 260px;
  }
  .empty-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 24px 30px;
    text-align: center;
    max-width: 380px;
    box-shadow: var(--shadow-sm);
  }
  .empty-ico {
    display: inline-grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent-text);
    margin-bottom: 4px;
  }
  .empty-actions {
    display: flex;
    gap: 8px;
  }
  .empty-card h3 {
    margin: 0;
    font-size: 14px;
    color: var(--text-strong);
  }
  .empty-card p {
    margin: 2px 0 12px;
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.45;
  }
</style>
