<script lang="ts">
  /** An AI client has saved something while the user has changed it, too. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { scene } from "../sim7/scene.svelte";
</script>

{#if scene.offered}
  <div role="alert">
    <Icon name="bot" size={16} />
    <span>{t("Klient MCP „{0}” zapisał swoją wersję sygnałów i wizualizacji, a Ty masz zmiany, których on nie widział.", scene.offered.client)}</span>
    <button type="button" class="tia-btn tia-btn-primary" onclick={() => void scene.decide(true)}>{t("Weź wersję AI")}</button>
    <button type="button" class="tia-btn" onclick={() => void scene.decide(false)}>{t("Zostaw moją")}</button>
  </div>
{/if}

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    padding: 8px 16px;
    border-bottom: 1px solid var(--amber);
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 12.5px;
  }
  span {
    flex: 1;
    min-width: 240px;
  }
</style>
