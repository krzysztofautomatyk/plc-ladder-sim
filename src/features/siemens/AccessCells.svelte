<script lang="ts">
  /** The three columns about HMI, OPC UA and the web API: the same for tags and members. */
  import { t } from "../../shared/i18n/index.svelte";
  import type { SiemensTag } from "../../shared/types";
  import { accessOf } from "../../shared/project/siemensBlocks";

  let {
    name,
    of,
    set,
  }: { name: string; of: { siemens?: SiemensTag | null }; set: (change: Partial<SiemensTag>) => unknown } = $props();
  const access = $derived(accessOf(of));
  const COLUMNS = $derived([
    ["accessible", t("Dostępna z HMI/OPC UA/Web API")],
    ["writable", t("Zapis z HMI/OPC UA/Web API")],
    ["visible", t("Widoczna w HMI engineering")],
  ] as const);
</script>

{#each COLUMNS as [key, label] (key)}
  <td class="tick">
    <input
      type="checkbox"
      checked={access[key]}
      disabled={key !== "accessible" && !access.accessible}
      aria-label={`${name}: ${label}`}
      onchange={(e) => set({ [key]: e.currentTarget.checked })}
    />
  </td>
{/each}
