<script lang="ts">
  import FunctionBlockBox from "../../components/shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { LadderElement } from "../../../../shared/lib/types";
  import { formatAddress, instanceName } from "../../lib/addressFormat";
  import { timeText } from "../../lib/elementFields";
  import { readTimerEt, readTimerQ } from "../../lib/memoryRead";
  import { plc } from "../../../../shared/stores/plc.svelte";

  let {
    element,
    active = false,
  }: ElementRenderProps<Extract<LadderElement, { type: "rto" }>> = $props();

  const mem = $derived(plc.memory);
  const online = $derived(
    mem.run_state === "run" || plc.status?.run_state === "run" || plc.status?.running === true
  );
  const et = $derived.by(() => {
    void mem.scan_count;
    return readTimerEt(mem, element.timer_index);
  });
  const tq = $derived.by(() => {
    void mem.scan_count;
    return readTimerQ(mem, element.timer_index);
  });
</script>

<FunctionBlockBox
  title="RTO"
  subtitle={instanceName("T", element.timer_index)}
  subtitleField="timer_index"
  online={online}
  rows={[
    { k: "PT", v: timeText(element.preset_ms), field: "preset_ms" },
    { k: "ET", v: "ms", val: `${et}`, live: true },
    { k: "Q", v: "", val: tq ? "1" : "0", live: true },
    { k: "→", v: element.done_address ? formatAddress(element.done_address) : "—", field: "done_address" },
    { k: "R", v: element.reset_address ? formatAddress(element.reset_address) : "—", field: "reset_address" },
  ]}
  hot={active || tq}
/>
