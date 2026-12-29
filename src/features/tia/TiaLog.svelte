<script lang="ts">
  /** What is being done now, and everything that was done, with the time. */
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { tick } from "svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { copyToClipboard } from "../../shared/lib/copyToClipboard";
  import { downloadText } from "../../shared/lib/downloadText";
  import { tia } from "./tia.svelte";

  let list = $state<HTMLElement>();
  let copied = $state(false);
  const time = (at: number) => new Date(at).toLocaleTimeString(localeTag());
  const MARKS = { title: "", step: "…", ok: "✓", info: "·", warning: "!", error: "✕" };

  // The newest line stays in sight.
  $effect(() => {
    void tia.log.length;
    void tick().then(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  async function copy() {
    copied = await copyToClipboard(tia.logText());
    setTimeout(() => (copied = false), 2000);
  }
</script>

{#if tia.log.length}
  <section class="card">
    <div class="head">
      <h2><Icon name="terminal" size={14} /> {t("Przebieg")}</h2>
      <button type="button" class="tia-btn" onclick={copy}>{copied ? t("✓ Skopiowano") : t("Kopiuj")}</button>
      <button type="button" class="tia-btn" onclick={() => downloadText("tia-portal-log.txt", tia.logText())}
        >{t("Zapisz log")}</button
      >
      <button type="button" class="tia-btn" disabled={!!tia.busy} onclick={() => (tia.log = [])}>{t("Wyczyść")}</button>
    </div>
    <ol bind:this={list}>
      {#each tia.log as line, i}
        {@const now = i === tia.log.length - 1 && !!tia.busy}
        <li class={line.kind} class:now>
          <time>{time(line.at)}</time>
          <span class="mark">{#if now}<span class="spinner"></span>{:else}{line.kind === "step" ? "✓" : MARKS[line.kind]}{/if}</span>
          <span>{line.text}</span>
        </li>
      {/each}
    </ol>
  </section>
{/if}

<style>
  .head {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .head h2 {
    flex: 1;
  }
  ol {
    margin: 0;
    padding: 8px 10px;
    list-style: none;
    max-height: 300px;
    overflow: auto;
    border: 1px solid var(--tia-border);
    border-radius: 6px;
    background: var(--bg-app);
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.7;
    user-select: text;
  }
  li {
    display: grid;
    grid-template-columns: 74px 18px 1fr;
    gap: 6px;
    overflow-wrap: anywhere;
  }
  time {
    color: var(--text-muted);
  }
  .title {
    margin-top: 6px;
    font-weight: 700;
  }
  .step {
    color: var(--text-muted);
  }
  .now {
    color: var(--text);
  }
  .ok .mark {
    color: var(--green-text);
  }
  .warning {
    color: var(--amber-text);
  }
  .error {
    color: var(--red-text);
  }
</style>
