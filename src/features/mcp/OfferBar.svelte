<script lang="ts">
  /** An AI client has changed something in the open project. Nothing of it counts before the user agrees. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { scene } from "../sim7/scene.svelte";
  import { clientImport } from "./follow.svelte";
</script>

{#snippet bar(text: string, decide: (yes: boolean) => Promise<void>)}
  <div role="alert">
    <Icon name="bot" size={16} />
    <span>{text}</span>
    <Button kind="primary" onclick={() => void decide(true)}>{t("Weź wersję AI")}</Button>
    <Button onclick={() => void decide(false)}>{t("Zostaw moją")}</Button>
  </div>
{/snippet}

{#if clientImport.offered}
  {@render bar(t("Klient MCP (AI) zmienił wartości startowe w otwartym projekcie S7. Symulator może już z nich korzystać."), (yes) => clientImport.decide(yes))}
{/if}
{#if scene.offered}
  {@render bar(
    scene.offered.conflict
      ? t("Klient MCP „{0}” zapisał swoją wersję sygnałów i wizualizacji, a Ty masz zmiany, których on nie widział.", scene.offered.client)
      : t("Klient MCP „{0}” zapisał nową wersję sygnałów i wizualizacji.", scene.offered.client),
    (yes) => scene.decide(yes),
  )}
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
    font-size: 14px;
  }
  span {
    flex: 1;
    min-width: 240px;
  }
</style>
