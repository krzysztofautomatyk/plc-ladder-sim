<script lang="ts">
  /** Is the user in the group that TIA Portal asks for? Adds them and restarts Windows. */
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { tia } from "../../shared/stores/tia.svelte";
  import { unsaved } from "../../shared/stores/unsaved.svelte";
  import { saveProjectNow } from "../../app/projectActions";

  const access = $derived(tia.access);
  const busy = $derived(!!tia.busy);
  const close = () => (tia.askingAccess = false);

  async function leave(how: "restart" | "sign_out") {
    if (unsaved.anyDirty) {
      if (!(await saveProjectNow())) {
        tia.error = "Nie udało się zapisać projektu, więc komputer nie został uruchomiony ponownie.";
        return;
      }
      // The backend refuses while it knows of unsaved edits; it hears of the save now.
      await new Promise((done) => setTimeout(done, 400));
    }
    await tia.leave(how);
  }
</script>

<Dialog title="Dostęp do TIA Portal" width={540} onClose={close}>
  <div class="body">
    {#if busy}
      <p class="state"><span class="spinner"></span> {tia.busy}…</p>
    {:else if access}
      <ul>
        <li class:good={access.group_exists}>
          <Icon name={access.group_exists ? "check" : "x"} size={15} /> Grupa „Siemens TIA Openness” istnieje w Windows
        </li>
        <li class:good={access.member}>
          <Icon name={access.member ? "check" : "x"} size={15} /> Konto <strong>{access.user}</strong> należy do grupy
        </li>
        <li class:good={access.active}>
          <Icon name={access.active ? "check" : "x"} size={15} /> Windows uwzględnia grupę w tej sesji
        </li>
      </ul>
      {#if access.active}
        <p class="state ok">Wszystko w porządku. Aplikacja może łączyć się z TIA Portal.</p>
      {:else if access.member}
        <p>
          Konto jest już w grupie, ale Windows uwzględni to dopiero po ponownym uruchomieniu komputera albo
          wylogowaniu. <strong>Uruchomić ponownie teraz?</strong>
        </p>
        <p class="notice">
          Zapisz wcześniej projekty w TIA Portal i innych programach. Projekt w tej aplikacji zapisze się sam.
        </p>
      {:else if access.group_exists}
        <p>
          Konto nie należy do grupy, więc TIA Portal odmówi połączenia. <strong>Dodać je teraz?</strong> Windows
          zapyta o zgodę administratora.
        </p>
      {:else}
        <p>
          Tę grupę tworzy instalator TIA Portal. Uruchom go i zaznacz składnik <strong>TIA Portal Openness</strong>,
          a potem sprawdź dostęp ponownie.
        </p>
      {/if}
    {/if}
    {#if tia.error && !busy}<p class="fault-banner" role="alert">{tia.error}</p>{/if}
  </div>
  {#snippet footer()}
    {#if access && !access.active && access.member}
      <button type="button" class="tia-btn" onclick={close}>Później</button>
      <button type="button" class="tia-btn" disabled={busy} onclick={() => leave("sign_out")}>Tylko wyloguj</button>
      <button type="button" class="tia-btn tia-btn-primary" disabled={busy} onclick={() => leave("restart")}
        >Uruchom ponownie teraz</button
      >
    {:else if access && !access.active && access.group_exists}
      <button type="button" class="tia-btn" onclick={close}>Nie teraz</button>
      <button type="button" class="tia-btn tia-btn-primary" disabled={busy} onclick={() => tia.addAccess()}
        >Tak, dodaj mnie</button
      >
    {:else}
      <button type="button" class="tia-btn" disabled={busy} onclick={() => tia.checkAccess()}>Sprawdź ponownie</button>
      <button type="button" class="tia-btn tia-btn-primary" onclick={close}>Zamknij</button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .body {
    display: grid;
    gap: 12px;
    font-size: 13px;
  }
  .body p {
    margin: 0;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--red-text);
  }
  li.good {
    color: var(--green-text);
  }
  .state {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .ok {
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--green-soft);
    color: var(--green-text);
  }
  .notice {
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--amber-soft);
  }
  .spinner {
    width: 14px;
    height: 14px;
    border: 2px solid var(--accent);
    border-right-color: transparent;
    border-radius: 50%;
    animation: turn 0.9s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
</style>
