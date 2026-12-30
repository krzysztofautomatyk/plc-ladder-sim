<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { LadderElement } from "../../../types";

  let { element, active = false }: ElementRenderProps<Extract<LadderElement, { type: "edge" }>> = $props();
</script>

<FunctionBlockBox title="{element.op.toUpperCase()}_TRIG" rows={[{ k: "CLK", v: "Q" }]} hot={active} />
