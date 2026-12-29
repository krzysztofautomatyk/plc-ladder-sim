<script lang="ts">
  /** Copies of the chosen networks, each on the next addresses. */
  import Button from "../../../shared/components/Button.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import NumberInput from "../../../shared/components/NumberInput.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { formatAddress } from "../../../shared/ladder/address/addressFormat";
  import { operandsOf } from "../../../shared/ladder/address/addressMap";
  import { symbolAt } from "../../../shared/ladder/elementFields";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { MAX_COPIES, planCopies, suggestSteps, type Steps } from "../../../shared/ladder/shiftedCopies";

  let { onClose }: { onClose: () => void } = $props();

  // The window is modal: the networks cannot change behind it.
  const rungs = untrack(() => ladder.sourceNetworks());
  const labels = untrack(() => ladder.labelsOf(rungs));
  const operands = operandsOf(rungs);

  let copies = $state(1);
  /** Steps set by hand; the rest follows the number of copies. */
  let own = $state<Steps>({});
  let withTags = $state(true);

  const steps = $derived<Steps>({ ...suggestSteps(rungs, copies, plc.programs, plc.memoryConfig), ...own });
  const plan = $derived(
    planCopies({ rungs, labels }, copies, steps, withTags, plc.programs, plc.symbols, plc.memoryConfig),
  );

  const insert = () => ladder.insertCopies(plan);

  const numbers = $derived(rungs.map((r) => plc.program.rungs.findIndex((x) => x.id === r.id) + 1));
  const shownTargets = (key: string) => {
    const all = plan.targets[key] ?? [];
    return all.length > 5 ? `${all.slice(0, 3).join(", ")} … ${all.at(-1)}` : all.join(", ");
  };
</script>

<Dialog
  title={t("Kopie z kolejnymi adresami")}
  subtitle={numbers.length === 1 ? t("Network {0} · {1}", numbers[0], rungs[0]!.comment || t("bez opisu")) : t("Sieci: {0}", numbers.join(", "))}
  width={620}
  {onClose}
  onSubmit={insert}
>
  <label class="count">
    {t("Ile kopii")}
    <NumberInput value={copies} min={1} max={MAX_COPIES} label={t("Ile kopii")} oninput={(n) => (copies = n)} onEnter={insert} class="num" />
  </label>

  {#if operands.length}
    <table>
      <thead>
        <tr><th>{t("Adres")}</th><th>{t("Tag")}</th><th>{t("Co ile")}</th><th>{t("W kopiach")}</th></tr>
      </thead>
      <tbody>
        {#each operands as o (o.key)}
          {@const address = formatAddress(o.address)}
          <tr>
            <td><code>{address}</code></td>
            <td class="muted">{symbolAt(plc.symbols, o.address)?.name ?? "—"}</td>
            <td>
              <NumberInput
                value={steps[o.key]}
                min={0}
                max={999}
                label={t("Co ile zmienia się {0}", address)}
                oninput={(n) => (own = { ...own, [o.key]: n })}
                onEnter={insert}
                class="num"
              />
            </td>
            <td>{#if steps[o.key]}<code>{shownTargets(o.key)}</code>{:else}<span class="muted">{t("wspólny")}</span>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted">{t("Co ile: 0 zostawia ten sam adres we wszystkich kopiach. Timery i liczniki dostają wolne numery.")}</p>
  {:else}
    <p class="muted">{t("Te sieci nie mają adresów do przesunięcia.")}</p>
  {/if}

  {#each plan.errors as error (error)}<p class="error" role="alert">{error}</p>{/each}
  {#each plan.notes as note (note)}<p class="warn">{note}</p>{/each}

  {#if plan.tags.length || !withTags}
    <label class="check"><input type="checkbox" bind:checked={withTags} />{t("Utwórz tagi dla nowych adresów")}</label>
    {#if plan.tags.length}
      <p class="muted tags">
        {plan.tags.slice(0, 12).map((t) => `${t.address_display} ${t.name}`).join(", ")}{plan.tags.length > 12 ? "…" : ""}
      </p>
    {/if}
  {/if}

  {#snippet footer()}
    <Button onclick={onClose}>{t("Anuluj")}</Button>
    <Button type="submit" kind="primary" disabled={plan.errors.length > 0}>{t("Dodaj kopie ({0})", copies)}</Button>
  {/snippet}
</Dialog>

<style>
  .count {
    display: flex;
    align-items: center;
    gap: 12px;
    font-weight: 600;
  }
  :global(.num) {
    width: 64px;
    min-height: 28px;
    text-align: right;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--bg-card);
    padding: 4px 10px 4px 0;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }
  td {
    padding: 4px 10px 4px 0;
    border-top: 1px solid var(--border-subtle);
  }
  code {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--accent-text);
  }
  p {
    margin: 0;
  }
  .muted {
    color: var(--text-muted);
  }
  .error {
    color: var(--red-text);
    font-weight: 600;
  }
  .warn {
    color: var(--amber-text);
    font-weight: 600;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .tags {
    padding-left: 22px;
  }
</style>
