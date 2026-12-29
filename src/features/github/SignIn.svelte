<script lang="ts">
  /** Signing in: through the browser, with GitHub CLI, or with a token that is pasted once. */
  import Button from "../../shared/components/Button.svelte";
  import Field from "../../shared/components/Field.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { api } from "../../shared/ipc/api";
  import { github } from "./github.svelte";

  let token = $state("");
  const busy = $derived(!!github.busy);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!token.trim()) return;
    const given = token;
    token = "";
    await github.signIn(given);
  }
</script>

<section>
  <h2>{t("Zaloguj się do GitHuba")}</h2>
  {#if github.code}
    <p>{t("Wpisz ten kod na stronie, która otworzyła się w przeglądarce:")}</p>
    <p class="code">{github.code}</p>
    <Button onclick={() => void github.stopSignIn()}>{t("Przerwij")}</Button>
  {:else}
    {#if github.status?.browser || github.status?.tool}
      <div class="ways">
        {#if github.status.browser}
          <Button kind="primary" disabled={busy} onclick={() => void github.signInBrowser()}>
            <Icon name="github" size={16} /> {t("Zaloguj przez przeglądarkę")}
          </Button>
        {/if}
        {#if github.status.tool}
          <Button kind={github.status.browser ? undefined : "primary"} disabled={busy} title={t("Użyj logowania z programu GitHub CLI (gh) na tym komputerze")} onclick={() => void github.signInTool()}>
            <Icon name="terminal" size={16} /> {t("Użyj konta z GitHub CLI")}
          </Button>
        {/if}
      </div>
    {/if}
    <form onsubmit={submit}>
      <Field label={t("Token dostępu")} hint={t("Utwórz token z uprawnieniem „repo”, skopiuj go i wklej tutaj. Zostanie w pęku kluczy systemu, a nie w pliku.")}>
        {#snippet children(id, describedby)}
          <input {id} type="password" autocomplete="off" spellcheck="false" aria-describedby={describedby} bind:value={token} disabled={busy} />
        {/snippet}
      </Field>
      <div class="ways">
        <Button type="submit" disabled={busy || !token.trim()}>{t("Zaloguj tokenem")}</Button>
        <Button onclick={() => void api.githubPage({ kind: "new_token" })}>
          <Icon name="undock" size={16} /> {t("Utwórz token na GitHubie")}
        </Button>
      </div>
    </form>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 16px;
    max-width: 560px;
  }
  form {
    display: grid;
    gap: 12px;
  }
  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .code {
    font-family: var(--font-mono);
    font-size: 28px;
    letter-spacing: 2px;
    user-select: text;
  }
</style>
