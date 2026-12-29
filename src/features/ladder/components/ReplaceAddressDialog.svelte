<script lang="ts">
  /** One address in place of another, with every place shown before the change. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { formatAddress } from "../../../shared/ladder/address/addressFormat";
  import { bankOf } from "../../../shared/ladder/address/banks";
  import { planReplace, type ReplaceScope } from "../../../shared/ladder/address/addressReplace";
  import { resolveAddress } from "../../../shared/ladder/elementFields";
  import type { FreePrefix } from "../../../shared/ladder/address/freeAddress";
  import { ladder } from "../lib/ladderEditing.svelte";
  import ValueInput from "./shared/ValueInput.svelte";

  let { onClose }: { onClose: () => void } = $props();

  type Where = "networks" | "program" | "project";

  const uid = $props.id();
  const first = untrack(() => ladder.firstAddress);
  const rungIds = untrack(() => (plc.activeProgram.kind === "main" ? [] : ladder.sourceNetworks().map((r) => r.id)));
  let from = $state(first);
  let to = $state("");
  let where = $state<Where>("project");
  let withTag = $state(true);
  let withWatch = $state(true);
  let refused = $state<{ from: string; to: string }>({ from: "", to: "" });

  const numbers = $derived(
    rungIds.map((id) => plc.program.rungs.findIndex((r) => r.id === id) + 1).filter(Boolean),
  );
  const choices = $derived<{ id: Where; label: string }[]>([
    { id: "project", label: t("Cały projekt") },
    { id: "program", label: t("Program {0}", plc.activeProgram.name) },
    ...(numbers.length
      ? [{ id: "networks" as const, label: numbers.length === 1 ? t("Network {0}", numbers[0]) : t("Zaznaczone sieci ({0})", numbers.length) }]
      : []),
  ]);
  const scope = $derived<ReplaceScope>(
    where === "project"
      ? {}
      : { programId: plc.activeProgram.id, ...(where === "networks" ? { rungIds } : {}) },
  );

  const source = $derived(resolveAddress(from, plc.symbols));
  const target = $derived(resolveAddress(to, plc.symbols));
  const plan = $derived(
    source && target
      ? planReplace(plc.programs, source, target, scope, plc.symbols, plc.memoryConfig)
      : null,
  );
  /** A free address of the same area is the usual target. */
  const usual = $derived.by((): FreePrefix[] => {
    if (!source || bankOf(source)) return [];
    const prefix = formatAddress(source).match(/^[A-Z]+/)?.[0];
    return prefix && prefix !== "IW" ? [prefix as FreePrefix] : [];
  });
  const count = $derived(plan?.places.length ?? 0);

  const meaning = (text: string) => {
    const a = resolveAddress(text, plc.symbols);
    if (!a) return "";
    const tag = plc.symbols.find((s) => s.area === a.area && s.index === a.index);
    return `${formatAddress(a)} · ${tag ? [tag.name, tag.comment].filter(Boolean).join(" · ") : t("bez tagu")}`;
  };

  function apply() {
    if (!plan || plan.error || !source || !target) return;
    ladder.replaceAddress(plan, source, target, withTag, withWatch && where === "project");
  }
</script>

{#snippet field(key: "from" | "to", label: string)}
  <div class="field">
    <label for="{uid}-{key}">{label}</label>
    <ValueInput
      id="{uid}-{key}"
      bind:value={
        () => (key === "from" ? from : to),
        (v) => {
          if (key === "from") from = v;
          else to = v;
          refused[key] = "";
        }
      }
      kind="any"
      {label}
      autofocus={key === (first ? "to" : "from")}
      usual={key === "to" ? usual : []}
      invalid={!!refused[key]}
      describedBy="{uid}-{key}-note"
      onblur={() => (refused[key] = "")}
      onRefuse={(text) => (refused[key] = t("Nie ma takiego adresu ani tagu: „{0}”.", text))}
    />
    <small id="{uid}-{key}-note" class:error={!!refused[key]}>
      {refused[key] || meaning(key === "from" ? from : to) || t("Adres albo nazwa tagu")}
    </small>
  </div>
{/snippet}

<Dialog title={t("Zamień adres")} width={620} {onClose} onSubmit={apply}>
  <div class="pair">
    {@render field("from", t("Zamień"))}
    {@render field("to", t("Na"))}
  </div>

  <fieldset>
    <legend>{t("Gdzie")}</legend>
    {#each choices as c (c.id)}
      <label class="choice"><input type="radio" name="{uid}-where" value={c.id} bind:group={where} />{c.label}</label>
    {/each}
  </fieldset>

  {#if plan}
    {#if plan.error}<p class="error" role="alert">{plan.error}</p>{/if}
    {#each plan.notes as note (note)}<p class="note">{note}</p>{/each}
    {#if count}
      <ul class="places" aria-label={t("Miejsca do zmiany")}>
        {#each plan.places as p, i (i)}
          <li class:bad={!!p.error}>
            <span class="where">{t("{0}, Network {1}", p.programName, p.network)}</span>
            <span class="role">{p.role}</span>
            <code>{p.before} → {p.after}</code>
          </li>
        {/each}
      </ul>
    {/if}
    {#if plan.tag}
      <label class="choice">
        <input type="checkbox" bind:checked={withTag} />
        {t("Przenieś też tag {0} (Cofnij go nie przywraca, zmienisz go w PLC Tags)", plan.tag.name)}
      </label>
    {/if}
    {#if where === "project" && count && !plan.error}
      <label class="choice"><input type="checkbox" bind:checked={withWatch} />{t("Zmień też w tabelach Watch")}</label>
      <p class="note">{t("Mapa Modbus zostaje bez zmian.")}</p>
    {/if}
  {:else}
    <p class="note">{t("Wpisz oba adresy, a zobaczysz każde miejsce, które się zmieni. T0 oznacza cały timer z jego czasem TV0.")}</p>
  {/if}

  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={onClose}>{t("Anuluj")}</button>
    <button type="submit" class="tia-btn tia-btn-primary" disabled={!plan || !!plan.error}>
      {t("Zamień{0}", count ? ` (${count})` : "")}
    </button>
  {/snippet}
</Dialog>

<style>
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }
  .field label,
  legend {
    display: block;
    margin-bottom: 5px;
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 4px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 18px;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 24px;
  }
  p {
    margin: 0;
  }
  .note {
    color: var(--text-muted);
  }
  .error {
    color: var(--red-text);
    font-weight: 600;
  }
  .places {
    max-height: 230px;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  li {
    display: grid;
    grid-template-columns: minmax(130px, auto) 1fr auto;
    gap: 14px;
    padding: 6px 11px;
  }
  li + li {
    border-top: 1px solid var(--border-subtle);
  }
  .where {
    font-weight: 600;
  }
  .role {
    color: var(--text-muted);
  }
  code {
    font-family: var(--font-mono);
    font-weight: 700;
    color: var(--accent-text);
  }
  .bad code {
    color: var(--red-text);
  }
</style>
