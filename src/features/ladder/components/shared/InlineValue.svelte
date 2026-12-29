<script lang="ts">
  /**
   * One value typed on the diagram. Enter accepts, Tab goes on to the next value
   * of the network (Shift+Tab back), Escape leaves the old one. Refused text stays with its reason.
   */
  import { t } from "../../../../shared/i18n/index.svelte";
  import type { LadderElement } from "../../../../shared/types";
  import { plc } from "../../../../shared/stores/plc.svelte";
  import { COIL_TYPES, fieldsOf, fieldText, refusal, takesConstant } from "../../../../shared/ladder/elementFields";
  import { typeOfField } from "../../../../shared/ladder/numberTypes";
  import { isSiemens } from "../../../../shared/ladder/address/addressFormat";
  import type { FreePrefix } from "../../../../shared/ladder/address/freeAddress";
  import { ladder } from "../../lib/ladderEditing.svelte";
  import ValueInput from "./ValueInput.svelte";

  let { element, field }: { element: LadderElement; field: string } = $props();

  const def = $derived(fieldsOf(element.type).find((f) => f.key === field));
  // svelte-ignore state_referenced_locally (the box starts from the value and then belongs to the user)
  let text = $state(fieldText(element, field));
  let error = $state("");
  let done = false;
  let box = $state<HTMLSpanElement>();

  function focusCell() {
    box?.closest<HTMLElement>("[data-element-id]")?.focus({ preventScroll: true });
  }

  /** Where a free address is most often looked for. */
  const usual = $derived.by((): FreePrefix[] => {
    if ((COIL_TYPES as readonly string[]).includes(element.type)) return ["Q", "M"];
    if (field === "dest") return isSiemens() ? ["MR"] : ["R"];
    return field === "done_address" ? ["M"] : [];
  });

  function accept(step: 0 | 1 | -1 = 0) {
    if (done) return;
    // Before the commit, which can take this box off the page.
    done = true;
    const cell = box?.closest<HTMLElement>("[data-element-id]");
    error = ladder.commitInline(text, step) ?? "";
    if (error) done = false;
    else if (!ladder.inline) cell?.focus({ preventScroll: true });
  }

  function onKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      accept();
    } else if (e.key === "Tab") {
      e.preventDefault();
      accept(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      done = true;
      focusCell();
      ladder.cancelInline();
    }
  }

  /** A click elsewhere accepts good text; bad text is dropped, but not silently. */
  function onBlur() {
    if (done) return;
    done = true;
    const reason = ladder.commitInline(text);
    if (!reason) return;
    ladder.cancelInline();
    plc.message = t("Nie zmieniono wartości. {0}", reason);
  }
</script>

{#if def}
  <span class="inline-value" bind:this={box}>
    <ValueInput
      bind:value={
        () => text,
        (v) => {
          text = v;
          error = "";
        }
      }
      kind={def.kind}
      type={typeOfField(element, field)}
      constants={takesConstant(field)}
      label={def.label}
      inline
      invalid={!!error}
      onPick={() => accept()}
      {usual}
      onRefuse={(typed) => (error = refusal(element, field, typed, ladder.fieldContext()))}
      onkeydown={onKey}
      onblur={onBlur}
    />
    {#if error}<span class="why" role="alert">{error}</span>{/if}
  </span>
{/if}

<style>
  .inline-value {
    position: relative;
    display: block;
    width: 78px;
  }
  .why {
    position: absolute;
    bottom: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    z-index: 71;
    width: max-content;
    max-width: 240px;
    padding: 5px 8px;
    border: 1px solid var(--red);
    border-radius: 6px;
    background: var(--bg-card);
    box-shadow: var(--shadow-md);
    color: var(--red-text);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 600;
    line-height: 1.35;
    white-space: normal;
    text-align: left;
  }
</style>
