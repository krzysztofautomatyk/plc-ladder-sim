<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { LadderElement } from "../../../types";
  import { formatAddress } from "../../address/addressFormat";
  import { readMemoryBit } from "../../memoryRead";
  import { plc } from "../../../stores/plc.svelte";

  let { element, active = false }: ElementRenderProps<Extract<LadderElement, { type: "bistable" }>> = $props();
  const online = $derived(plc.status?.run_state === "run");
  const [first, second] = $derived(element.op === "sr" ? ["S", "R1"] : ["R", "S1"]);
  const on = $derived(readMemoryBit(plc.memory, element.address));
</script>

<FunctionBlockBox
  title={element.op.toUpperCase()}
  subtitle={formatAddress(element.address)}
  subtitleField="address"
  {online}
  rows={[
    { k: first, v: "" },
    { k: second, v: formatAddress(element.other_address), field: "other_address" },
    { k: "Q", v: "", val: on ? "1" : "0", live: true },
  ]}
  hot={active}
/>
