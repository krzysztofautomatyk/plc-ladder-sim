<script lang="ts">
  /** The messages of this session, opened from the status bar. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { messages } from "../../shared/stores/messages.svelte";

  const time = (at: Date) => at.toLocaleTimeString(localeTag());

  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    messages.toggle();
  }
  function focus(node: HTMLElement) {
    const before = document.activeElement as HTMLElement | null;
    node.focus();
    // Somebody who clicks elsewhere keeps the new place.
    return { destroy: () => void ((node.contains(document.activeElement) || document.activeElement === document.body) && before?.isConnected && before.focus({ preventScroll: true })) };
  }
</script>

<div class="messages" role="dialog" aria-label={t("Komunikaty")} tabindex="-1" onkeydown={onKey} use:focus>
  <header>
    <h2>{t("Komunikaty")}</h2>
    <Button disabled={messages.list.length === 0} onclick={() => messages.clear()}>{t("Wyczyść")}</Button>
    <button type="button" class="icon-btn" title={t("Zamknij")} aria-label={t("Zamknij")} onclick={() => messages.toggle()}>
      <Icon name="x" size={16} />
    </button>
  </header>
  {#if messages.list.length === 0}
    <p class="none">{t("Nie ma jeszcze żadnych komunikatów.")}</p>
  {:else}
    <ul>
      {#each messages.list as m (m.id)}
        <li class:problem={m.problem}>
          <span class="sign"><Icon name={m.problem ? "warning" : "info"} size={16} /></span>
          <span class="text">
            {#if m.problem}<strong>{t("Problem:")}</strong>{/if}
            {m.text}
            {#if m.times > 1}<em>{t("({0} razy)", m.times)}</em>{/if}
          </span>
          <time datetime={m.at.toISOString()}>{time(m.at)}</time>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .messages {
    position: fixed;
    right: 8px;
    bottom: 34px;
    z-index: 940;
    display: flex;
    flex-direction: column;
    width: min(520px, calc(100vw - 16px));
    max-height: min(480px, calc(100vh - 100px));
    background: var(--bg-card);
    color: var(--text);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-md);
  }
  .messages:focus {
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 8px 8px 16px;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
  }
  li {
    display: flex;
    gap: 8px;
    padding: 8px 16px;
    font-size: 14px;
    line-height: 1.4;
    border-bottom: 1px solid var(--border-subtle);
  }
  .sign {
    flex-shrink: 0;
    padding-top: 2px;
    color: var(--cds-support-info);
  }
  .problem .sign {
    color: var(--red-text);
  }
  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }
  time {
    flex-shrink: 0;
    font-size: 12px;
    line-height: 20px;
    color: var(--text-muted);
  }
  .none {
    margin: 0;
    padding: 16px;
    font-size: 14px;
    color: var(--text-muted);
  }
</style>
