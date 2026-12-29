<script lang="ts">
  /** What to print, and the pages for it. */
  import Button from "../../../shared/components/Button.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { tick } from "svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import { labelOf, mirror } from "../mirror.svelte";
  import PrintPages from "./PrintPages.svelte";
  import { PART, printable, printing } from "./printing.svelte";

  const open = $derived(mirror.current === null ? undefined : mirror.items.get(mirror.current));
  const block = $derived(open?.kind === "block" && !open.error ? open : undefined);
  let what = $state<"block" | "group" | "all">("block");
  let data = $state(false);
  let face = $state(true);
  let part = $state(0);
  const scope = $derived(what === "block" && !block ? "all" : what);
  const all = $derived(
    scope === "block" && block
      ? [block]
      : printable([...mirror.items.values()].filter((i) => scope === "all" || i.group === block?.group), data),
  );
  const count = $derived(Math.ceil(all.length / PART));
  const at = $derived(Math.min(part, Math.max(0, count - 1)));
  const chosen = $derived(all.slice(at * PART, (at + 1) * PART));
  const running = $derived(printing.total > 0);

  async function run() {
    if (running || !chosen.length) return;
    mirror.select("");
    await printing.run(chosen, face, async () => {
      await tick();
      printing.asking = false;
      await tick();
      // The pages need a moment for their first layout.
      await new Promise((done) => setTimeout(done, 100));
    });
  }
  function close() {
    printing.stop();
    printing.asking = false;
  }
</script>

{#if printing.asking}
  <Dialog title={t("Drukuj lub zapisz jako PDF")} width={520} onClose={close} onSubmit={run}>
    <div class="body">
      {#if block}
        <label><input type="radio" bind:group={what} value="block" disabled={running} /> {t("Ten blok:")} <strong>{labelOf(block)}</strong></label>
        {#if block.group}<label><input type="radio" bind:group={what} value="group" disabled={running} /> {t("Folder „{0}”", block.group)}</label>{/if}
      {/if}
      <label><input type="radio" name="scope" checked={scope === "all"} disabled={running} onchange={() => (what = "all")} /> {t("Cały program")}</label>
      <hr />
      <label><input type="checkbox" bind:checked={face} disabled={running} /> {t("Interfejs bloków (parametry i zmienne)")}</label>
      {#if scope !== "block"}<label><input type="checkbox" bind:checked={data} disabled={running} /> {t("Także bloki danych")}</label>{/if}
      {#if count > 1}
        <label>
          {t("Część")}
          <select bind:value={part} disabled={running}>
            {#each { length: count } as _, i (i)}
              <option value={i}>{i + 1} z {count}: {all[i * PART]?.name} … {all[Math.min(all.length, (i + 1) * PART) - 1]?.name}</option>
            {/each}
          </select>
        </label>
        <p>{t("Duży program drukuje się w częściach po {0} bloków.", PART)}</p>
      {/if}
      <p>
        {#if running}{t("Przygotowanie {0} z {1}…", printing.loaded, printing.total)}{:else}{t("Bloków: {0}. W oknie drukowania wybierz „Zapisz jako PDF” albo drukarkę.", chosen.length)}{/if}
      </p>
    </div>
    {#snippet footer()}
      <Button onclick={close}>{t("Anuluj")}</Button>
      <Button kind="primary" disabled={running || !chosen.length} onclick={run}>{t("Drukuj…")}</Button>
    {/snippet}
  </Dialog>
{/if}
{#if printing.items.length}<PrintPages items={printing.items} face={printing.face} />{/if}

<style>
  .body {
    display: grid;
    gap: 9px;
    font-size: 14px;
  }
  hr {
    width: 100%;
    border: 0;
    border-top: 1px solid var(--border);
  }
  p {
    margin: 0;
    color: var(--text-muted);
  }
  select {
    max-width: 420px;
  }
</style>
