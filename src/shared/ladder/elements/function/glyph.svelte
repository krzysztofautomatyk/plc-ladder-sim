<script lang="ts">
  import FunctionBlockBox from "../_shared/FunctionBlockBox.svelte";
  import type { ElementRenderProps } from "../_shared/types";
  import type { Address, LadderElement } from "../../../types";
  import { formatAddress } from "../../address/addressFormat";
  import { readMemoryBit } from "../../memoryRead";
  import { liveOperand, NUM_NAMES, typeOfField } from "../../numberTypes";
  import { plc } from "../../../stores/plc.svelte";

  let { element, active = false }: ElementRenderProps<Extract<LadderElement, { type: "function" }>> = $props();

  const PINS = {
    limit: ["MN", "IN", "MX"],
    sel: ["G", "IN0", "IN1"],
    mux: ["K", "IN0", "IN1"],
    norm_x: ["MIN", "VALUE", "MAX"],
    scale_x: ["MIN", "VALUE", "MAX"],
  } as const;
  const type = $derived(element.data_type ?? "word");
  const online = $derived(plc.status?.run_state === "run");
  const row = (k: string, field: string, at: Address) => {
    if (field === "a" && element.op === "sel") return { k, v: formatAddress(at), val: readMemoryBit(plc.memory, at) ? "1" : "0", live: true, field };
    const of = typeOfField(element, field);
    const { addr, val } = liveOperand(plc.memory, at, of);
    return { k, v: addr, val, live: true, field, at, type: of };
  };
  const rows = $derived([
    row(PINS[element.op][0], "a", element.a),
    row(PINS[element.op][1], "b", element.b),
    row(PINS[element.op][2], "c", element.c),
    ...(element.op !== "mux" ? [] : [element.d ? row("ELSE", "d", element.d) : { k: "ELSE", v: "—", field: "d" }]),
    row("OUT", "dest", element.dest),
  ]);
</script>

<FunctionBlockBox title={element.op.toUpperCase()} subtitle={type === "word" ? "" : NUM_NAMES[type]} {online} {rows} hot={active} />
