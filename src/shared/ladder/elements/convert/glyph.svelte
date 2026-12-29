<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { LadderElement } from "../../../types";
  import { liveOperand, NUM_NAMES } from "../../numberTypes";
  import { plc } from "../../../stores/plc.svelte";

  let {
    element,
    active = false,
  }: ElementRenderProps<Extract<LadderElement, { type: "convert" }>> = $props();

  // Depend on scan_count so values refresh every PLC scan while RUN.
  const mem = $derived(plc.memory);
  const online = $derived(
    mem.run_state === "run" || plc.status?.run_state === "run" || plc.status?.running === true
  );
  const src = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.source, element.from);
  });
  const dst = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.dest, element.to);
  });
</script>

<FunctionBlockBox
  title="CONV"
  subtitle={`${NUM_NAMES[element.from]}→${NUM_NAMES[element.to]}`}
  online={online}
  rows={[
    { k: "IN", v: src.addr, val: src.val, live: true, field: "source", at: element.source, type: element.from },
    { k: "OUT", v: dst.addr, val: dst.val, live: true, field: "dest", at: element.dest, type: element.to },
  ]}
  hot={active}
/>
