<script lang="ts">
  /** Remarks of a transfer, or messages of the compiler of TIA Portal. */
  import type { TiaFinding } from "../../shared/lib/types";

  let { list }: { list: TiaFinding[] } = $props();

  const LEVELS = { error: "BŁĄD", warning: "UWAGA", info: "INFO" };
  const BADGES = { error: "fault", warning: "warn", info: "" };
</script>

{#if list.length}
  <div class="scroll">
    <table class="tia-table">
      <thead><tr><th style="width:80px"></th><th style="width:26%">Gdzie</th><th>Co</th></tr></thead>
      <tbody>
        {#each list as f}
          <tr>
            <td><span class="tia-badge {BADGES[f.level]}">{LEVELS[f.level]}</span></td>
            <td>{f.at}</td>
            <td>{f.message}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .scroll {
    max-height: 260px;
    overflow: auto;
    border: 1px solid var(--tia-border);
    border-radius: 6px;
  }
</style>
