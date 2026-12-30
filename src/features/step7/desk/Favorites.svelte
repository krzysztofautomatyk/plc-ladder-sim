<script lang="ts">
  /** The instructions that are used all the time, over the networks: click or drag. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { INSTRUCTIONS } from "../model/instructions";
  import type { Desk } from "./desk.svelte";
  import { drag } from "./drag.svelte";

  let { desk, ladder, short = false }: { desk: Desk; ladder: boolean; /** Little room: boxes are only in the list of instructions. */ short?: boolean } = $props();
  const find = (name: string, negated = false) => INSTRUCTIONS().find((i) => i.name === name && !!i.negated === negated)!;
  const LAD: [string, boolean, string, string][] = [["Contact", false, "–| |–", "F9"], ["Contact", true, "–|/|–", "F10"], ["Coil", false, "–( )–", "Shift+F7"], ["SCoil", false, "–(S)–", ""], ["RCoil", false, "–(R)–", ""], ["TON", false, "TON", ""], ["Move", false, "MOVE", ""]];
  const FBD: [string, boolean, string, string][] = [["A", false, "&", "F9"], ["O", false, ">=1", "F10"], ["Coil", false, "=", "Shift+F7"], ["SCoil", false, "S", ""], ["RCoil", false, "R", ""], ["TON", false, "TON", ""], ["Move", false, "MOVE", ""]];
  const own = $derived((ladder ? LAD : FBD).filter(([name]) => !short || (name !== "TON" && name !== "Move")).map(([name, negated, sign, keys]) => ({ what: find(name, negated), sign, keys })));
</script>

<div class="favorites" class:short role="toolbar" aria-label={t("Ulubione instrukcje")}>
  {#each own as { what, sign, keys } (sign)}
    <button type="button" data-favorite={sign} title={keys ? `${what.title} (${keys})` : what.title} aria-label={what.title} onpointerdown={(e) => drag.press(e, { kind: "instruction", what }, what.title)} onclick={() => !drag.justNow && void desk.pick(what)}>{sign}</button>
  {/each}
  <button type="button" title={t("Pusty blok: wpisz, co to ma być (F8)")} aria-label={t("Pusty blok")} onclick={(e) => { const at = e.currentTarget.getBoundingClientRect(); desk.emptyBox({ x: at.left, y: at.bottom + 4 }); }}>??</button>
  {#if ladder}
    <span class="gap"></span>
    <button type="button" title={t("Styk równolegle do zaznaczonych (Shift+F10)")} aria-label={t("Styk równolegle")} onclick={() => void desk.parallel()}>
      <svg width="26" height="18" viewBox="0 0 26 18"><path d="M0 5H9M17 5H26M9 1V9M17 1V9M4 5V14H22V5" /></svg>
    </button>
    <button type="button" title={t("Otwórz gałąź (Shift+F8)")} aria-label={t("Otwórz gałąź")} onclick={() => desk.openBranch()}>
      <svg width="26" height="18" viewBox="0 0 26 18"><path d="M0 4H26M8 4V14H20M16 10L20 14L16 18" /></svg>
    </button>
    <button type="button" title={t("Zamknij gałąź (Shift+F9)")} aria-label={t("Zamknij gałąź")} onclick={() => desk.closeBranch()}>
      <svg width="26" height="18" viewBox="0 0 26 18"><path d="M0 4H26M4 14H18V4M14 8L18 4L22 8" /></svg>
    </button>
  {/if}
  <button type="button" title={t("Neguj zaznaczony styk albo wejście (Alt+F9)")} aria-label={t("Neguj")} onclick={() => desk.invert()}>NOT</button>
</div>

<style>
  .favorites {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    align-items: center;
  }
  button {
    display: grid;
    place-items: center;
    min-width: 38px;
    height: 28px;
    padding: 0 7px;
    border: 1px solid transparent;
    background: none;
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: 13px;
    white-space: nowrap;
    cursor: pointer;
    touch-action: none;
  }
  button:hover,
  button:focus-visible {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
  }
  .gap {
    width: 1px;
    height: 20px;
    margin: 0 4px;
    background: var(--border);
  }
  .short {
    gap: 0;
  }
  .short button {
    padding-inline: 4px;
  }
</style>
