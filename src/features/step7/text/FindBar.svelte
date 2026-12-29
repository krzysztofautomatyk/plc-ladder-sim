<script lang="ts">
  /** Finds and replaces in the code of one network, or goes to a line. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Button from "../../../shared/components/Button.svelte";

  let { text, mode, close, show, line, replace }: {
    text: string;
    mode: "find" | "line";
    close: () => void;
    show: (from: number, to: number) => unknown;
    line: (n: number) => void;
    replace: (text: string) => void;
  } = $props();
  let wanted = $state("");
  let other = $state("");
  let at = $state(-1);
  let field = $state<HTMLInputElement>();
  $effect(() => {
    void mode;
    field?.focus();
  });
  const places = $derived.by(() => {
    const out: number[] = [];
    const what = wanted.toLowerCase();
    if (!what || mode === "line") return out;
    const all = text.toLowerCase();
    for (let i = all.indexOf(what); i >= 0 && out.length < 5000; i = all.indexOf(what, i + what.length)) out.push(i);
    return out;
  });
  async function go(by: 1 | -1) {
    if (!places.length) return;
    at = (at + by + places.length) % places.length;
    await show(places[at]!, places[at]! + wanted.length);
    field?.focus({ preventScroll: true });
  }
  function one() {
    const from = places[Math.max(0, at)];
    if (from === undefined) return;
    replace(text.slice(0, from) + other + text.slice(from + wanted.length));
  }
  function every() {
    let next = "";
    let last = 0;
    for (const from of places) {
      next += text.slice(last, from) + other;
      last = from + wanted.length;
    }
    if (places.length) replace(next + text.slice(last));
  }
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape") close();
    else if (e.key === "Enter" && mode === "line") line(Number(wanted) || 1);
    else if (e.key === "Enter") void go(e.shiftKey ? -1 : 1);
    else return;
    e.preventDefault();
  }
</script>

<div class="find" role="search">
  <input bind:this={field} bind:value={wanted} oninput={() => (at = -1)} onkeydown={key} placeholder={mode === "line" ? t("Numer wiersza") : t("Znajdź")} aria-label={mode === "line" ? t("Numer wiersza") : t("Znajdź")} />
  {#if mode === "find"}
    <span>{places.length ? `${Math.max(0, at) + 1}/${places.length}` : wanted ? t("brak") : ""}</span>
    <input bind:value={other} onkeydown={key} placeholder={t("Zamień na")} aria-label={t("Zamień na")} />
    <Button disabled={!places.length} onclick={one}>{t("Zamień")}</Button>
    <Button disabled={!places.length} onclick={every}>{t("Zamień wszystkie")}</Button>
  {/if}
  <Button aria-label={t("Zamknij")} onclick={close}>×</Button>
</div>

<style>
  .find {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin-bottom: 8px;
    font-family: var(--font-ui);
  }
  input {
    width: 180px;
  }
  span {
    min-width: 40px;
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
