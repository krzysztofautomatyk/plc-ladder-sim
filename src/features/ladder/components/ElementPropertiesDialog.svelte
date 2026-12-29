<script lang="ts">
  /**
   * Properties of one instruction. Every address is one box that takes an
   * address or the name of a tag and is checked while it is typed. The rules are
   * the same as for typing on the diagram: `elementFields`.
   */
  import { t } from "../../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import type { CmpOp, LadderElement, MathOp, NumType } from "../../../shared/types";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { getRegistryEntry } from "../../../shared/ladder/elements";
  import { formatAddress } from "../../../shared/ladder/address/addressFormat";
  import {
    convertElement,
    fieldsOf,
    fieldText,
    refusal,
    symbolAt,
    takesConstant,
    timeText,
    TYPE_NAMES,
    typeFamily,
    writeField,
    writeFields,
    type FieldDef,
    type NewTag,
  } from "../../../shared/ladder/elementFields";
  import { COMPARE_OPS, MATH_OPS, NUM_TYPE_HELP, TYPE_HELP } from "../../../shared/ladder/elementHelp";
  import { NUM_NAMES, NUM_TYPES, operandText, typeOfField } from "../../../shared/ladder/numberTypes";
  import { ladder } from "../lib/ladderEditing.svelte";
  import ValueInput from "./shared/ValueInput.svelte";

  interface Props {
    element: LadderElement;
    /** Text above the element that replaces the name of the tag. */
    label?: string;
    subtitle?: string;
    onClose: () => void;
    onApply: (el: LadderElement, label: string, tags: NewTag[]) => void;
  }
  let { element, label = "", subtitle = "", onClose, onApply }: Props = $props();

  const uid = $props.id();
  // One dialog edits one element; the drafts belong to the person who types.
  let draft = $state.raw(untrack(() => $state.snapshot(element) as LadderElement));
  let caption = $state(untrack(() => label));
  const textsOf = (el: LadderElement) =>
    Object.fromEntries(fieldsOf(el.type).map((f) => [f.key, fieldText(el, f.key)]));
  let texts = $state<Record<string, string>>(untrack(() => textsOf(draft)));
  let touched = $state<Record<string, boolean>>({});
  /** Why the last key was not let in; gone with the next good one. */
  let refused = $state<Record<string, string>>({});

  const fields = $derived(fieldsOf(draft.type));
  const family = $derived(typeFamily(draft.type));
  const ops = $derived(draft.type === "math" ? MATH_OPS() : draft.type === "compare" ? COMPARE_OPS() : []);
  const result = $derived(writeFields(draft, texts, ladder.fieldContext()));

  const errorOf = (f: FieldDef) => refused[f.key] || (touched[f.key] ? (result.errors[f.key] ?? "") : "");

  /** What the typed text means: the tag at an address, or the address of a tag. */
  function meaning(f: FieldDef): string {
    if (result.errors[f.key]) return f.hint ?? "";
    const text = (texts[f.key] ?? "").trim();
    if (!text) return f.hint ?? "";
    if (f.kind === "time") {
      const r = writeField(draft, f.key, text, ladder.fieldContext());
      const ms = r.ok && "preset_ms" in r.element ? r.element.preset_ms : 0;
      return `${timeText(ms)} = ${ms} ms`;
    }
    if (f.kind !== "bit" && f.kind !== "word") return "";
    const address = (result.element as unknown as Record<string, Parameters<typeof formatAddress>[0]>)[f.key]!;
    if (address.area === "constant") return t("stała");
    const fresh = result.tags.find(
      (t) => t.address.area === address.area && t.address.index === address.index,
    );
    if (fresh) return t("{0} · nowy tag {1}", formatAddress(address), fresh.name);
    const tag = symbolAt(plc.symbols, address);
    const name = tag ? [tag.name, tag.comment].filter(Boolean).join(" · ") : t("Brak tagu. Dopisz nazwę po spacji, aby go utworzyć");
    return `${operandText(address, typeOfField(draft, f.key))} · ${name}`;
  }

  /** Which number types the instruction has: one, or two for a conversion. */
  const numberChoices = $derived.by((): { key: string; label: string; value: NumType }[] => {
    if (draft.type === "convert") {
      return [
        { key: "from", label: t("Typ IN"), value: draft.from },
        { key: "to", label: t("Typ OUT"), value: draft.to },
      ];
    }
    return draft.type === "math" || draft.type === "move" || draft.type === "compare"
      ? [{ key: "data_type", label: t("Typ liczb"), value: draft.data_type ?? "word" }]
      : [];
  });

  /** The typed texts stay and are read again as the new type. */
  function setNumberType(key: string, type: NumType) {
    draft = { ...draft, [key]: type } as LadderElement;
    refused = {};
    for (const f of fields) if (f.kind === "word") touched[f.key] = true;
  }

  function setType(type: LadderElement["type"]) {
    if (type === draft.type) return;
    // Keep what is typed: write the good values, then carry the rest over.
    const old = texts;
    const next = convertElement(result.element, type);
    const from: Record<string, string> = { load_address: "reset_address", reset_address: "load_address" };
    draft = next;
    refused = {};
    texts = Object.fromEntries(
      fieldsOf(type).map((f) => [f.key, old[f.key] ?? old[from[f.key] ?? ""] ?? fieldText(next, f.key)]),
    );
  }

  function apply() {
    touched = Object.fromEntries(fields.map((f) => [f.key, true]));
    const bad = fields.find((f) => result.errors[f.key]);
    if (bad) {
      document.getElementById(`${uid}-${bad.key}`)?.focus();
      return;
    }
    onApply(result.element, caption, result.tags);
  }

  /** Arrow keys choose in a row of radio buttons. */
  function onRadioKey(e: KeyboardEvent) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const all = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>("button")];
    const next = all[(all.indexOf(document.activeElement as HTMLButtonElement) + step + all.length) % all.length];
    next?.focus();
    next?.click();
  }

  const ink = "currentColor";
</script>

<Dialog title={TYPE_NAMES()[draft.type]} {subtitle} width={480} {onClose} onSubmit={apply}>
  {#if family.length > 1}
    <!-- svelte-ignore a11y_interactive_supports_focus (the buttons inside take the focus) -->
    <div class="types" role="radiogroup" aria-label={t("Typ")} onkeydown={onRadioKey}>
      {#each family as type (type)}
        {@const entry = getRegistryEntry(type)}
        {@const Glyph = entry.Glyph}
        <button
          type="button"
          role="radio"
          aria-checked={type === draft.type}
          aria-label={TYPE_NAMES()[type]}
          title={TYPE_NAMES()[type]}
          tabindex={type === draft.type ? 0 : -1}
          onclick={() => setType(type)}
        >
          {#if "address" in draft}
            <Glyph element={entry.def.create()} strokeIn={ink} strokeOut={ink} strokeBody={ink} fillCoil="none" sw={2} active={false} />
          {:else}
            <b>{type.toUpperCase()}</b>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
  <p class="help">{TYPE_HELP()[draft.type]}</p>

  {#if ops.length}
    <!-- svelte-ignore a11y_interactive_supports_focus (the buttons inside take the focus) -->
    <div class="types ops" role="radiogroup" aria-label={t("Działanie")} onkeydown={onRadioKey}>
      {#each ops as o (o.op)}
        {@const on = "op" in draft && draft.op === o.op}
        <button
          type="button"
          role="radio"
          aria-checked={on}
          aria-label={o.name}
          title={o.name}
          tabindex={on ? 0 : -1}
          onclick={() => (draft = { ...draft, op: o.op as MathOp & CmpOp } as LadderElement)}
          ><b>{o.sign}</b></button
        >
      {/each}
    </div>
  {/if}

  {#each numberChoices as choice (choice.key)}
    <div class="field">
      <label for="{uid}-{choice.key}">{choice.label}</label>
      <div>
        <select
          id="{uid}-{choice.key}"
          value={choice.value}
          onchange={(e) => setNumberType(choice.key, e.currentTarget.value as NumType)}
        >
          {#each NUM_TYPES as type (type)}<option value={type}>{NUM_NAMES[type]}</option>{/each}
        </select>
        <small>{NUM_TYPE_HELP()[choice.value]}</small>
      </div>
    </div>
  {/each}

  {#each fields as f, i (f.key)}
    {@const error = errorOf(f)}
    <div class="field">
      <label for="{uid}-{f.key}">{f.label}</label>
      <div>
        <ValueInput
          id="{uid}-{f.key}"
          bind:value={
            () => texts[f.key] ?? "",
            (v) => {
              texts[f.key] = v;
              touched[f.key] = true;
              refused[f.key] = "";
            }
          }
          kind={f.kind}
          type={typeOfField(draft, f.key)}
          constants={takesConstant(f.key)}
          label={f.label}
          autofocus={i === 0}
          invalid={!!error}
          describedBy="{uid}-{f.key}-note"
          onblur={() => (refused[f.key] = "")}
          onRefuse={(text) => (refused[f.key] = refusal(draft, f.key, text, ladder.fieldContext()))}
          placeholder={f.optional ? t("puste") : ""}
        />
        <small id="{uid}-{f.key}-note" class:error={!!error}>{error || meaning(f)}</small>
      </div>
    </div>
  {/each}

  {#if draft.type !== "wire"}
    <div class="field">
      <label for="{uid}-caption">{t("Podpis")}</label>
      <div>
        <input id="{uid}-caption" type="text" maxlength="10" bind:value={caption} autocomplete="off" spellcheck="false" />
        <small>{t("Do 10 znaków. Puste pole: nazwa tagu.")}</small>
      </div>
    </div>
    <details>
      <summary>{t("Jak wpisać adres?")}</summary>
      <dl>
        <dt>I0, Q1, M2</dt>
        <dd>{t("wejście, wyjście, bit pamięci")}</dd>
        <dt>{t("R10, MR5, IW4")}</dt>
        <dd>{t("rejestr, rejestr wewnętrzny, rejestr wejściowy")}</dd>
        <dt>{t("R10.3, MR5.0")}</dt>
        <dd>{t("pojedynczy bit rejestru (0–15)")}</dd>
        <dt>T0, C1</dt>
        <dd>{t("wyjście timera, wyjście licznika")}</dd>
        <dt>{t("TV0, CV1")}</dt>
        <dd>{t("zmierzony czas, stan licznika")}</dd>
        <dt>{t("Start")}</dt>
        <dd>{t("nazwa z tablicy tagów")}</dd>
        <dt>{t("I5 Start")}</dt>
        <dd>{t("adres i jego nowy tag, do 10 znaków")}</dd>
      </dl>
    </details>
  {/if}

  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={onClose}>{t("Anuluj")}</button>
    <button type="submit" class="tia-btn tia-btn-primary">{t("Zastosuj")}</button>
  {/snippet}
</Dialog>

<style>
  .types {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 6px;
  }
  .types button {
    display: inline-grid;
    place-items: center;
    height: 44px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-card);
    color: var(--text);
    cursor: pointer;
  }
  .types button:hover {
    border-color: var(--accent);
  }
  .types button[aria-checked="true"] {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-text);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .types button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .ops button {
    height: 36px;
    font-size: 16px;
  }
  .help {
    color: var(--text-muted);
  }
  .field {
    display: grid;
    grid-template-columns: 116px 1fr;
    gap: 12px;
  }
  .field label {
    padding-top: 7px;
    font-weight: 600;
  }
  .field select,
  .field input {
    width: 100%;
    box-sizing: border-box;
    min-height: 32px;
    font-size: 13px;
  }
  small {
    display: block;
    margin-top: 4px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  small:empty {
    display: none;
  }
  .error {
    color: var(--red-text);
    font-weight: 600;
  }
  summary {
    cursor: pointer;
    color: var(--accent-text);
    font-weight: 600;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 3px 14px;
    margin: 8px 0 0;
  }
  dt {
    font-family: var(--font-mono);
    font-weight: 700;
    color: var(--text-strong);
  }
  dd {
    margin: 0;
    color: var(--text-muted);
  }
</style>
