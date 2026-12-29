<script lang="ts">
  /** Ready networks: choose one, give it addresses, see it, insert it. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { readValue, tagSymbol } from "../../../shared/ladder/elementFields";
  import type { FreePrefix } from "../../../shared/ladder/address/freeAddress";
  import { withFreeNumbers } from "../../../shared/ladder/ladderClipboard";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { deleteTemplate, saveAsTemplate } from "../lib/saveTemplate";
  import { fillTemplate, READY_NETWORKS, templateFields, type LadderTemplate } from "../../../shared/ladder/templates";
  import LadderNetwork from "./LadderNetwork.svelte";
  import ValueInput from "./shared/ValueInput.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const uid = $props.id();
  const fieldsFor = (t: LadderTemplate) => templateFields(t, plc.programs, plc.symbols, plc.memoryConfig);

  /** With the numbers that the timers will have in this project. */
  const numbered = (t: LadderTemplate) => ({ ...t, rungs: withFreeNumbers(t.rungs, plc.programs) });

  let chosen = $state.raw<LadderTemplate>(numbered(READY_NETWORKS[0]!));
  let fields = $state(untrack(() => fieldsFor(chosen)));
  /** Why the last key was not let in; gone with the next good one. */
  let refused = $state<Record<string, string>>({});
  let tried = $state(false);

  const filled = $derived(fillTemplate(chosen, fields, ladder.fieldContext()));
  /** The drawing shows the tags as they will be. */
  const symbols = $derived([...plc.symbols, ...filled.tags.map(tagSymbol)]);
  const wrong = $derived(Object.keys(filled.errors).length > 0);

  function choose(t: LadderTemplate) {
    chosen = numbered(t);
    fields = fieldsFor(chosen);
    refused = {};
    tried = false;
  }

  function insert() {
    tried = true;
    const bad = fields.find((f) => filled.errors[f.key]);
    if (bad) document.getElementById(`${uid}-${bad.key}`)?.focus();
    else ladder.insertTemplate(t("Wstawiono „{0}”", chosen.name), filled.rungs, chosen.labels, filled.tags);
  }

  /** Same words as at a field of an instruction. */
  function whyNot(kind: (typeof fields)[number]["kind"], label: string, text: string): string {
    const probe = /\S\s$/.test(text) ? `${text}x` : text;
    const read = readValue({ kind, label }, probe, ladder.fieldContext());
    return "error" in read ? read.error : t("Tej wartości nie można tu wpisać.");
  }

  const usual = (key: string): FreePrefix[] => {
    const prefix = ({ discrete: "I", coil: "Q", memory_bit: "M", holding: "R", memory_word: "MR" } as const)[
      key.split(":")[0] as "coil"
    ];
    return prefix ? [prefix] : [];
  };
</script>

{#snippet item(t: LadderTemplate)}
  <button type="button" class="item" aria-pressed={t.id === chosen.id} onclick={() => choose(t)}>{t.name}</button>
{/snippet}

<Dialog title={t("Gotowe sieci")} width={860} {onClose} onSubmit={insert}>
  <div class="cols">
    <nav aria-label={t("Lista gotowych sieci")}>
      {#each READY_NETWORKS as t (t.id)}{@render item(t)}{/each}
      <span class="cap">{t("Twoje")}</span>
      {#each plc.templates as t (t.id)}{@render item(t)}{:else}
        <p class="muted">{t("Zaznacz sieć w programie i zapisz ją, a będzie tu w każdym projekcie.")}</p>
      {/each}
      <button
        type="button"
        class="tia-btn"
        disabled={ladder.sourceNetworks().length === 0}
        onclick={async () => {
          const made = await saveAsTemplate();
          if (made) choose(made);
        }}>{t("Zapisz wybraną sieć…")}</button
      >
    </nav>

    <div class="main">
      {#if chosen.note}<p>{chosen.note}</p>{/if}
      <div class="fields">
        {#each fields as f, i (`${chosen.id}:${f.key}`)}
          {@const error = refused[f.key] || filled.errors[f.key] || ""}
          <div>
            <label for="{uid}-{f.key}">{f.label}</label>
            <ValueInput
              id="{uid}-{f.key}"
              bind:value={
                () => f.text,
                (v) => {
                  f.text = v;
                  refused[f.key] = "";
                }
              }
              kind={f.kind}
              label={f.label}
              autofocus={i === 0}
              usual={usual(f.key)}
              invalid={!!error}
              describedBy="{uid}-{f.key}-note"
              onblur={() => (refused[f.key] = "")}
              onRefuse={(text) => (refused[f.key] = whyNot(f.kind, f.label, text))}
            />
            <small id="{uid}-{f.key}-note" class:error={!!error}>{error}</small>
          </div>
        {/each}
      </div>
      <p class="muted">{t("Adresy są już wolne. Nowy tag dopiszesz po spacji, np.")} <code>I5 Start</code>.</p>
      <div class="preview" aria-label={t("Podgląd")}>
        {#each filled.rungs as rung, i (rung.id)}
          <LadderNetwork
            {rung}
            networkNo={i + 1}
            selected={false}
            active={false}
            isElementActive={() => false}
            labelFor={(id, el) => chosen.labels[id] ?? (el ? plc.labelForElement(el, symbols) : "")}
          />
        {/each}
      </div>
      {#if plc.templates.some((t) => t.id === chosen.id)}
        <button
          type="button"
          class="tia-btn remove"
          onclick={async () => {
            if (await deleteTemplate(chosen)) choose(READY_NETWORKS[0]!);
          }}>{t("Usuń z listy…")}</button
        >
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={onClose}>{t("Anuluj")}</button>
    <button type="submit" class="tia-btn tia-btn-primary" disabled={tried && wrong}>{t("Wstaw")}</button>
  {/snippet}
</Dialog>

<style>
  .cols {
    display: grid;
    grid-template-columns: 200px 1fr;
    gap: 20px;
    min-height: 0;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .item {
    padding: 7px 10px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text);
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
  }
  .item:hover {
    background: var(--bg-hover);
  }
  .item[aria-pressed="true"] {
    background: var(--accent-soft);
    color: var(--accent-text);
    font-weight: 700;
  }
  .cap {
    margin: 10px 10px 2px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-muted);
  }
  nav p {
    padding: 0 10px 8px;
    font-size: 11.5px;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  p {
    margin: 0;
  }
  .muted {
    color: var(--text-muted);
  }
  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 10px 14px;
  }
  label {
    display: block;
    margin-bottom: 4px;
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 3px;
    font-size: 11.5px;
  }
  small:empty {
    display: none;
  }
  .error {
    color: var(--red-text);
    font-weight: 600;
  }
  code {
    font-family: var(--font-mono);
  }
  .preview {
    max-height: 300px;
    overflow: auto;
    zoom: 0.8;
  }
  .remove {
    align-self: flex-start;
  }
</style>
