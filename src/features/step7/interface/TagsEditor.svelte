<script lang="ts">
  /** A table of PLC tags that is being written. */
  import Button from "../../../shared/components/Button.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { keymap } from "../../../shared/stores/keymap.svelte";
  import type { MirrorItem, MirrorTag } from "../../../shared/types/mirror";
  import { mirror } from "../../mirror/mirror.svelte";
  import { reasonText } from "../../sim7/words";
  import { onTop } from "../desk/desk.svelte";
  import { nextTag, TAG_TYPES, tagMistakes, tidyAddress } from "../model/tags";
  import { askDiscard } from "../session/ask";
  import type { Session } from "../session/session.svelte";
  import { sessions } from "../session/sessions.svelte";

  let { head, session, reopen, done }: { head: MirrorItem; session: Session; /** Begins again with the table of the project. */ reopen: () => void; /** Back to the table as it is read. */ done: () => void } = $props();
  const uid = $props.id();
  const tags = $derived(session.body.tags ?? []);
  const taken = $derived(new Set(mirror.tagsBeside(head.id).map((x) => x.name.toLowerCase())));
  const mistakes = $derived(tagMistakes(tags, taken));
  const wrong = $derived(mistakes.filter(Boolean).length);
  let search = $state("");
  const words = $derived(search.trim().toLowerCase());
  const rows = $derived(tags.map((tag, at) => ({ tag, at })).filter(({ tag }) => !words || `${tag.name} ${tag.address} ${mirror.tr(tag.comment)}`.toLowerCase().includes(words)));

  // Undo of the menu and of the keys belongs to this table while it is open.
  $effect(() => {
    onTop.table = true;
    return () => (onTop.table = false);
  });
  const put = (next: MirrorTag[], kind = "") => session.set({ ...session.body, tags: next }, kind);
  const change = (at: number, more: Partial<MirrorTag>) => put(tags.map((x, i) => (i === at ? { ...x, ...more } : x)));
  function add() {
    search = "";
    put([...tags, nextTag(tags)]);
  }
  function key(e: KeyboardEvent) {
    const pressed = keymap.pressed(e);
    if (pressed === "undo") session.undo();
    else if (pressed === "redo") session.redo();
    else if (pressed === "apply") void (wrong || sessions.apply(session));
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div onkeydown={key}>
  <div class="tia-page-header">
    <div>
      <h1>{head.name}</h1>
      <p>{t("Tagi zmieniają się tylko w tym projekcie. Do TIA Portal trzeba je przepisać ręcznie. Zmiana nazwy nie zmienia bloków, które używają tagu.")}</p>
    </div>
    <div class="tia-actions">
      <input type="search" placeholder={t("Filtruj…")} aria-label={t("Filtruj tabelę")} bind:value={search} />
      <Button aria-label={t("Cofnij")} title={t("Cofnij")} disabled={!session.canUndo} onclick={() => session.undo()}><Icon name="undo" size={16} /></Button>
      <Button aria-label={t("Ponów")} title={t("Ponów")} disabled={!session.canRedo} onclick={() => session.redo()}><Icon name="redo" size={16} /></Button>
      {#if session.dirty}<Button onclick={async () => (await askDiscard(session)) && reopen()}>{t("Porzuć zmiany")}</Button>
      {:else}<Button onclick={done}>{t("Zakończ edycję")}</Button>{/if}
      <Button kind="primary" disabled={sessions.busy || !session.dirty || wrong > 0} title={wrong ? t("Popraw najpierw błędy w tabeli: {0}", wrong) : keymap.hint("apply")} onclick={() => void sessions.apply(session)}><Icon name="check" size={16} /> {t("Zastosuj")}</Button>
    </div>
  </div>
  {#if session.refused.length && session.dirty}
    <div class="refused" role="alert">
      <b>{t("Nie zastosowano. Sterownik działa na poprzedniej wersji.")}</b>
      <ul>{#each session.refused.slice(0, 20) as r, i (i)}<li>{r.block ? `${r.block}: ` : ""}{reasonText(r)}</li>{/each}</ul>
      <Button disabled={sessions.busy} onclick={() => void (session.together ? sessions.applyAll(true) : sessions.apply(session, true))}>{t("Zapisz i wczytaj od nowa")}</Button>
    </div>
  {/if}
  <datalist id="{uid}-types">{#each TAG_TYPES as type (type)}<option value={type}></option>{/each}</datalist>
  <div class="tia-table-wrap">
    <table class="tia-table">
      <thead><tr><th>{t("Name")}</th><th>{t("Data type")}</th><th>{t("Address")}</th><th>{t("Comment")}</th><th></th></tr></thead>
      <tbody>
        {#each rows as { tag, at } (at)}
          <tr data-tag={tag.name} class:bad={!!mistakes[at]}>
            <td><input type="text" aria-label={t("Nazwa")} value={tag.name} onchange={(e) => change(at, { name: e.currentTarget.value.trim() })} />{#if mistakes[at]}<small role="alert">{mistakes[at]}</small>{/if}</td>
            <td><input type="text" list="{uid}-types" aria-label={t("Typ {0}", tag.name)} value={tag.type} onchange={(e) => change(at, { type: e.currentTarget.value.trim() })} /></td>
            <td><input type="text" aria-label={t("Adres {0}", tag.name)} value={tag.address} onchange={(e) => change(at, { address: tag.constant ? e.currentTarget.value.trim() : tidyAddress(e.currentTarget.value) })} />{#if tag.constant}<small class="plain">{t("stała")}</small>{/if}</td>
            <td><input type="text" class="wide" aria-label={t("Komentarz {0}", tag.name)} value={mirror.tr(tag.comment)} onchange={(e) => change(at, { comment: e.currentTarget.value })} /></td>
            <td><Button aria-label={t("Usuń {0}", tag.name)} title={t("Usuń {0}", tag.name)} onclick={() => put(tags.filter((_, i) => i !== at))}><Icon name="trash" size={16} /></Button></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <Button onclick={add}><Icon name="plus" size={16} /> {t("Dodaj tag")}</Button>
  </div>
</div>

<style>
  td input {
    width: 100%;
    min-width: 90px;
    box-sizing: border-box;
  }
  td .wide {
    min-width: 200px;
  }
  td small {
    display: block;
    margin-top: 2px;
    color: var(--red-text);
  }
  td .plain {
    color: var(--text-muted);
  }
  .bad input[aria-label] {
    border-color: var(--red);
  }
  .refused {
    margin: 10px 12px;
    padding: 8px 12px;
    border: 1px solid var(--red);
    background: var(--red-soft);
    color: var(--red-text);
    font-size: 12px;
  }
  input[type="search"] {
    width: 160px;
  }
</style>
