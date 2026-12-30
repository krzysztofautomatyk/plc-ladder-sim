<script lang="ts">
  /** The one bar above every page of an S7 project: where one is, the simulation, the search and how it is shown. */
  import type { Snippet } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import { t } from "../../shared/i18n/index.svelte";
  import { keymap } from "../../shared/stores/keymap.svelte";
  import SimBar from "../sim7/SimBar.svelte";
  import { refreshImport } from "../tia/refresh";
  import { tia } from "../tia/tia.svelte";
  import { mirror } from "./mirror.svelte";
  import { printing } from "./printing/printing.svelte";
  import { languageName } from "./texts";

  let { children, height = $bindable(0) }: { /** The way to the open block. */ children?: Snippet; height?: number } = $props();
  let width = $state(1000);
  /** Names give way to icons, so that the bar stays one line. */
  const narrow = $derived(width < 820);
  let menu = $state.raw<MenuRequest | null>(null);

  function more(e: MouseEvent & { currentTarget: HTMLElement }) {
    const box = e.currentTarget.getBoundingClientRect();
    menu = {
      x: box.right - 230,
      y: box.bottom + 2,
      label: t("Widok i druk"),
      sections: [
        ...(mirror.languages.length > 1
          ? [{ title: t("Język komentarzy i tytułów"), items: mirror.languages.map((l) => ({ label: languageName(l), checked: mirror.language === l, run: () => mirror.speak(l) })) }]
          : []),
        { items: [{ label: t("Adresy przy tagach"), title: t("Na przykład %I12.3 przed nazwą tagu"), checked: mirror.addresses, run: () => (mirror.addresses = !mirror.addresses) }] },
        {
          items: [
            { label: t("Odśwież zmienione"), icon: "refresh", title: t("Pobiera z TIA Portal tylko to, co się zmieniło"), disabled: !!tia.busy || !mirror.index?.path, run: () => refreshImport(false, false) },
            { label: t("Drukuj / PDF…"), icon: "printer", run: () => (printing.asking = true) },
          ],
        },
      ],
    };
  }
</script>

<div class="top" class:narrow bind:clientHeight={height} bind:clientWidth={width}>
  {@render children?.()}
  <span class="rest"></span>
  <SimBar short={width < 700} />
  <span class="end">
    <Button aria-label={t("Szukaj w całym projekcie…")} title={t("Szukaj w całym projekcie…")} onclick={() => (mirror.searching = true)}><Icon name="search" size={16} />{#if !narrow} {t("Szukaj")} {#if keymap.hint("search")}<kbd>{keymap.hint("search")}</kbd>{/if}{/if}</Button>
    <Button aria-label={t("Widok i druk")} title={t("Komentarze, adresy, odświeżanie z TIA Portal, druk")} aria-haspopup="menu" onclick={more}><Icon name="more" size={16} /></Button>
  </span>
</div>
{#if menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/if}

<style>
  .top {
    position: sticky;
    top: 0;
    z-index: 7;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    align-items: center;
    padding: 5px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
    font-size: 14px;
  }
  .narrow {
    gap: 4px;
    padding: 5px 8px;
  }
  .rest {
    flex: 1;
  }
  .end {
    display: flex;
    gap: 6px;
    align-items: center;
  }
</style>
