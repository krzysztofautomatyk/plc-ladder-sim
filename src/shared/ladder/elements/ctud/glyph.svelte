<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { Address, LadderElement } from "../../../types";
  import { formatAddress, instanceName } from "../../address/addressFormat";
  import { readCounterCv, readCounterQ } from "../../memoryRead";
  import { plc } from "../../../stores/plc.svelte";

  let {
    element,
    active = false,
  }: ElementRenderProps<Extract<LadderElement, { type: "ctud" }>> = $props();

  const mem = $derived(plc.memory);
  const online = $derived(
    mem.run_state === "run" || plc.status?.run_state === "run" || plc.status?.running === true
  );
  const cv = $derived.by(() => {
    void mem.scan_count;
    return readCounterCv(mem, element.counter_index);
  });
  const cq = $derived.by(() => {
    void mem.scan_count;
    return readCounterQ(mem, element.counter_index);
  });

  const bit = (a: Address | null | undefined) => formatAddress(a);
</script>

<FunctionBlockBox
  title="CTUD"
  subtitle={instanceName("C", element.counter_index)}
  subtitleField="counter_index"
  online={online}
  rows={[
    { k: "PV", v: `${element.preset}`, field: "preset" },
    { k: "CV", v: "", val: `${cv}`, live: true },
    { k: "CD", v: bit(element.down_address), field: "down_address" },
    { k: "R", v: bit(element.reset_address), field: "reset_address" },
    { k: "LD", v: bit(element.load_address), field: "load_address" },
    { k: "QU", v: bit(element.done_address), val: cq ? "1" : "0", live: true, field: "done_address" },
    { k: "QD", v: bit(element.zero_address), val: cv === 0 ? "1" : "0", live: true, field: "zero_address" },
  ]}
  hot={active || cq}
/>
