<script lang="ts" module>
  export type BlockQuestion =
    | { what: "add"; group: string; kind: "FC" | "DB" }
    | { what: "change"; key: string };
</script>

<script lang="ts">
  /** A new block, or name, number and folder of one that is there: as in TIA Portal. */
  import { t } from "../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { freeName, freeNumber } from "../../shared/project/siemensBlocks";
  import { siemens } from "./siemens.svelte";

  let { question, onClose }: { question: BlockQuestion; onClose: () => void } = $props();

  const uid = $props.id();
  const old = untrack(() => (question.what === "change" ? siemens.blocks.find((b) => b.key === question.key) : undefined));
  let kind = $state<"FC" | "DB">(untrack(() => (question.what === "add" ? question.kind : old?.kind === "DB" ? "DB" : "FC")));
  let typed = $state<string | null>(null);
  let manual = $state(!!old);
  let wanted = $state(untrack(() => String(old?.number ?? "")));
  let group = $state(untrack(() => (question.what === "add" ? question.group : (old?.group ?? ""))));
  let error = $state("");

  const names = $derived(siemens.otherNames(old?.key));
  const name = $derived(typed ?? old?.name ?? freeName(kind === "FC" ? "Blok" : "Dane", names));
  const free = $derived.by(() => {
    const taken = siemens.blocks.filter((b) => b.kind === kind).map((b) => b.number);
    return freeNumber(kind === "DB" ? [1, ...taken] : taken);
  });
  const KINDS = [
    { id: "FC", title: t("Funkcja (FC)"), text: t("Program w LAD, wywoływany z OB1 albo z innego bloku."), icon: "layers" },
    { id: "DB", title: t("Blok danych (DB)"), text: t("Zmienne z wartością początkową, Retain i dostępem z HMI/OPC UA."), icon: "table" },
  ] as const;

  async function submit() {
    const number = manual ? Number(wanted || NaN) : null;
    if (old) {
      error = await siemens.changeBlock(old.key, name, number ?? old.number);
      if (!error) {
        const key = old.kind === "DB" ? `db:${name.trim()}` : old.key;
        siemens.move(key, group);
      }
    } else error = siemens.addBlock(kind, name, number, group);
    if (!error) onClose();
  }
</script>

<Dialog title={old ? t("Właściwości: {0} [{1}{2}]", old.name, old.kind, old.number) : t("Dodaj nowy blok")} width={520} {onClose} onSubmit={submit}>
  <div class="body">
    {#if !old}
      <div class="kinds" role="radiogroup" aria-label={t("Rodzaj bloku")}>
        {#each KINDS as k (k.id)}
          <label class:chosen={kind === k.id}>
            <input type="radio" name="{uid}-kind" value={k.id} bind:group={kind} />
            <Icon name={k.icon} size={18} />
            <span><strong>{k.title}</strong><small>{k.text}</small></span>
          </label>
        {/each}
      </div>
    {/if}
    <label class="field">
      {t("Nazwa")}
      <input
        data-autofocus
        value={name}
        maxlength="60"
        autocomplete="off"
        spellcheck="false"
        oninput={(e) => {
          typed = e.currentTarget.value;
          error = "";
        }}
      />
    </label>
    <div class="field">
      {t("Numer")}
      <span class="number">
        <label><input type="radio" name="{uid}-number" checked={!manual} disabled={!!old} onchange={() => (manual = false)} /> {t("automatyczny")}</label>
        <label><input type="radio" name="{uid}-number" checked={manual} onchange={() => (manual = true)} /> {t("ręczny")}</label>
        <span class="prefix">{kind}</span>
        <input
          class="digits"
          inputmode="numeric"
          aria-label={t("Numer bloku")}
          disabled={!manual}
          value={manual ? wanted : String(free)}
          oninput={(e) => {
            wanted = e.currentTarget.value.replace(/\D/g, "").slice(0, 5);
            e.currentTarget.value = wanted;
            error = "";
          }}
        />
      </span>
    </div>
    <label class="field">
      {t("Grupa")}
      <select bind:value={group}>
        <option value="">{t("Program blocks")}</option>
        {#each siemens.groups as g (g)}<option value={g}>{g.replaceAll("/", " / ")}</option>{/each}
      </select>
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={onClose}>{t("Anuluj")}</button>
    <button type="submit" class="tia-btn tia-btn-primary">{old ? t("Zapisz") : t("Dodaj")}</button>
  {/snippet}
</Dialog>

<style>
  .body {
    display: grid;
    gap: 14px;
    font-size: 12.5px;
  }
  .kinds {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .kinds label {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
  }
  .kinds label.chosen {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .kinds input {
    position: absolute;
    opacity: 0;
  }
  .kinds label:focus-within {
    outline: 2px solid var(--accent);
  }
  .kinds span {
    display: grid;
  }
  small {
    color: var(--text-muted);
  }
  .field {
    display: grid;
    gap: 5px;
    font-weight: 600;
  }
  .field > input,
  .field > select {
    min-height: 34px;
    font-size: 13px;
    font-weight: 400;
  }
  .number {
    display: flex;
    gap: 12px;
    align-items: center;
    font-weight: 400;
  }
  .number label {
    display: flex;
    gap: 5px;
    align-items: center;
  }
  .prefix {
    margin-left: auto;
    font-family: var(--font-mono);
    font-weight: 700;
  }
  .digits {
    width: 80px;
    min-height: 32px;
    font-family: var(--font-mono);
  }
  .error {
    margin: 0;
    color: var(--red-text);
  }
</style>
