<script lang="ts">
  /** The slider of a register in a watch table: what it is moved to goes into the PLC while it moves. */
  import { onDestroy } from "svelte";
  import ValueSlider from "../../shared/components/ValueSlider.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { paced } from "../../shared/lib/steps";
  import type { ParsedVar } from "../../shared/ladder/address/addressFormat";
  import type { WatchItem } from "../../shared/types";
  import { nameFor, rangeOf, writeWord } from "./watchCell";

  let { parsed, item, value }: { parsed: ParsedVar; item: WatchItem; value: number } = $props();
  const range = $derived(rangeOf(item));
  /** Where the hand is: the value of the PLC comes a moment later. */
  let held = $state<number | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const slide = paced((n) => writeWord(parsed, n));
  onDestroy(() => {
    clearTimeout(timer);
    slide.flush();
  });

  function change(n: number, done: boolean) {
    held = n;
    slide.push(n);
    clearTimeout(timer);
    if (!done) return;
    slide.flush();
    timer = setTimeout(() => (held = null), 600);
  }
</script>

<ValueSlider value={held ?? value} {...range} label={t("Wartość {0}", nameFor(parsed))} onchange={change} />
