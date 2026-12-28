<script lang="ts">
  /** The three columns about HMI, OPC UA and the web API: the same for tags and members. */
  import { plc } from "../../shared/stores/plc.svelte";
  import type { PlcSymbol } from "../../shared/lib/types";
  import { accessOf } from "./blocks";
  import { siemens } from "./siemens.svelte";

  let { tag }: { tag: PlcSymbol } = $props();
  const access = $derived(accessOf(tag));
  const COLUMNS = [
    ["accessible", "Dostępna z HMI/OPC UA/Web API"],
    ["writable", "Zapis z HMI/OPC UA/Web API"],
    ["visible", "Widoczna w HMI engineering"],
  ] as const;

  async function set(key: (typeof COLUMNS)[number][0], value: boolean) {
    const error = await siemens.setAccess(tag, { [key]: value });
    if (error) plc.message = error;
  }
</script>

{#each COLUMNS as [key, label] (key)}
  <td class="tick">
    <input
      type="checkbox"
      checked={access[key]}
      disabled={key !== "accessible" && !access.accessible}
      aria-label={`${tag.name}: ${label}`}
      onchange={(e) => set(key, e.currentTarget.checked)}
    />
  </td>
{/each}
