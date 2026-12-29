<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { LadderElement } from "../../../types";
  import { liveOperand, NUM_NAMES } from "../../numberTypes";
  import { plc } from "../../../stores/plc.svelte";

  let {
    element,
    active = false,
  }: ElementRenderProps<Extract<LadderElement, { type: "move" }>> = $props();

  // Depend on scan_count so values refresh every PLC scan while RUN.
  const type = $derived(element.data_type ?? "word");
  const mem = $derived(plc.memory);
  const online = $derived(
    mem.run_state === "run" || plc.status?.run_state === "run" || plc.status?.running === true
  );
  const src = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.source, type);
  });
  const dst = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.dest, type);
  });
</script>

<FunctionBlockBox
  title="MOVE"
  subtitle={type === "word" ? "" : NUM_NAMES[type]}
  online={online}
  rows={[
    { k: "IN", v: src.addr, val: src.val, live: true, field: "source", at: element.source, type },
    { k: "OUT", v: dst.addr, val: dst.val, live: true, field: "dest", at: element.dest, type },
  ]}
  hot={active}
/>
