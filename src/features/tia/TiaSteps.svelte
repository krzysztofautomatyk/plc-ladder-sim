<script lang="ts">
  /** What a transfer will do with each object. */
  import { t } from "../../shared/i18n/index.svelte";
  import type { TiaPreview } from "../../shared/types";

  let { list }: { list: TiaPreview["steps"] } = $props();

  const ACTIONS = $derived({ create: t("utworzy"), replace: t("zastąpi"), keep: t("bez zmian") });
  const KINDS: Record<string, string> = $derived({ tag: "Tag", IDB: t("DB instancji") });
</script>

<div class="scroll">
  <table class="tia-table">
    <thead><tr><th style:width="110px">{t("Rodzaj")}</th><th>{t("Nazwa")}</th><th style:width="120px">{t("Transfer")}</th><th>{t("Szczegóły")}</th></tr></thead>
    <tbody>
      {#each list as step (step.kind + step.name)}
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
