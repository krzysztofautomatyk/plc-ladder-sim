<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { LadderElement } from "../../../types";
  import { liveOperand, NUM_NAMES } from "../../numberTypes";
  import { plc } from "../../../stores/plc.svelte";

  let {
    element,
    active = false,
  }: ElementRenderProps<Extract<LadderElement, { type: "math" }>> = $props();

  const type = $derived(element.data_type ?? "word");
  const mem = $derived(plc.memory);
  const online = $derived(
    mem.run_state === "run" || plc.status?.run_state === "run" || plc.status?.running === true
  );
  const a = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.a, type);
  });
  const b = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.b, type);
  });
  const d = $derived.by(() => {
    void mem.scan_count;
    void mem.holding_registers.length;
    return liveOperand(mem, element.dest, type);
  });
</script>

<FunctionBlockBox
  title={element.op.toUpperCase()}
  subtitle={type === "word" ? "" : NUM_NAMES[type]}
  online={online}
  rows={[
    { k: "IN1", v: a.addr, val: a.val, live: true, field: "a", at: element.a, type },
    { k: "IN2", v: b.addr, val: b.val, live: true, field: "b", at: element.b, type },
    { k: "OUT", v: d.addr, val: d.val, live: true, field: "dest", at: element.dest, type },
  ]}
  hot={active}
/>
