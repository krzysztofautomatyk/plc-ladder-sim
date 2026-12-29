<script lang="ts">
  /** A station as it hangs on its rail: one module beside the other, with slot and addresses. */
  import { t } from "../../../shared/i18n/index.svelte";
  import DevicePicture from "../hardware/DevicePicture.svelte";
  import { addressText, orderOf } from "../hardware/hardware";
  import { isAnalog, moduleName } from "../hardware/io";
  import { pictures } from "../hardware/pictures.svelte";
  import type { MirrorHardware } from "../../../shared/types/mirror";

  let { modules, chosen, choose }: { modules: MirrorHardware[]; chosen: MirrorHardware | null; choose: (m: MirrorHardware) => void } = $props();

  const nameOf = (m: MirrorHardware) => moduleName({ device: "", item: m, slot: 0, area: "I", start: 0, bits: 0 });
  /** What it does, for the colour of the label, as on the modules themselves. */
  function kindOf(m: MirrorHardware): string {
    const type = `${nameOf(m)} ${orderOf(m.type)}`;
    if (/\bF-|Fail|136-6/i.test(type)) return "safe";
    if (/\bDI\b|\bDQ\/DI/i.test(type)) return "di";
    if (/\bDQ\b|\bDO\b|\bRQ\b/i.test(type)) return "dq";
    if (/\bAI\b|\bAQ\b/i.test(type)) return "ai";
    if (/server|BA 2x|PS |PM /i.test(type)) return "none";
    return m.class === "CPU" || m.class === "HM" ? "head" : "other";
  }
  const addresses = (m: MirrorHardware) => [m, ...(m.items ?? [])].flatMap((i) => i.addresses ?? []).map((a) => addressText(a, isAnalog(m))).filter(Boolean);
</script>

<div class="rail" role="listbox" aria-label={t("Moduły w stacji")}>
  {#each modules as m, i (i)}
    <button type="button" class="module {kindOf(m)}" class:wide={kindOf(m) === "head"} role="option" aria-selected={chosen === m} class:chosen={chosen === m} title="{m.name} · {nameOf(m)}" onclick={() => choose(m)}>
      <span class="slot">{m.position}</span>
      {#if pictures.of(nameOf(m))}<DevicePicture model={nameOf(m)} size={96} />
      {:else}
        <span class="front">
          <i class="label"></i>
          <span class="type">{nameOf(m)}</span>
          <span class="leds">{#each { length: 8 } as _, n (n)}<i></i>{/each}</span>
        </span>
      {/if}
      <strong>{m.name}</strong>
      <small>{#each addresses(m) as a (a)}<span>{a}</span>{:else}—{/each}</small>
    </button>
  {/each}
</div>

<style>
  .rail {
    position: relative;
    display: flex;
    gap: 3px;
    padding: 18px 16px 14px;
    overflow-x: auto;
    align-items: stretch;
  }
  .rail::before {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    top: 78px;
    height: 18px;
    background: linear-gradient(var(--border-strong), var(--border));
  }
  .module {
    position: relative;
    display: grid;
    grid-template-rows: auto 1fr auto auto;
    gap: 3px;
    justify-items: center;
    width: 104px;
    flex-shrink: 0;
    padding: 4px;
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    background: var(--bg-card);
    color: inherit;
    font: inherit;
    font-size: 10.5px;
    cursor: pointer;
  }
  .wide {
    width: 130px;
  }
  .module:hover,
  .chosen {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }
  .slot {
    font-weight: 700;
    color: var(--text-muted);
  }
  .front {
    display: grid;
    grid-template-rows: 12px 1fr 26px;
    width: 100%;
    height: 96px;
    border-radius: 2px;
    background: #c9d0d4;
    color: #1f262b;
    overflow: hidden;
  }
  .label {
    background: #7b868d;
  }
  .di .label {
    background: #f4f6f7;
  }
  .dq .label {
    background: #2b2f33;
  }
  .ai .label {
    background: #6f9fc4;
  }
  .safe .label {
    background: #f6d400;
  }
  .type {
    padding: 3px 2px;
    font-size: 9.5px;
    font-weight: 700;
    overflow: hidden;
  }
  .leds {
    display: grid;
    grid-template-columns: repeat(4, 6px);
    gap: 3px;
    place-content: center;
    background: #4a555d;
  }
  .leds i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #8d989f;
  }
  strong,
  small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small span {
    display: block;
  }
  small {
    font-family: var(--font-mono);
    color: var(--accent-text);
  }
</style>
