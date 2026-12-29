<script lang="ts">
  /** A new repository for the open project. */
  import { untrack } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import Field from "../../shared/components/Field.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { github } from "./github.svelte";
  import { repositoryName } from "./words";

  let name = $state(untrack(() => repositoryName(plc.projectName)));
  let description = $state("");
  let isPrivate = $state(true);
  const problem = $derived(name && !/^[A-Za-z0-9._-]{1,100}$/.test(name) ? t("Tylko litery bez polskich znaków, cyfry, kropka, myślnik i podkreślenie.") : "");
</script>

<section>
  <h2>{t("Wyślij projekt „{0}” na GitHub", plc.projectName)}</h2>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      if (name && !problem) void github.publish(name, description.trim(), isPrivate);
    }}
  >
    <Field label={t("Nazwa repozytorium")} error={problem} hint={t("Powstanie jako {0}", `${github.account?.login ?? ""}/${name}`)}>
      {#snippet children(id, describedby)}
        <input {id} maxlength="100" spellcheck="false" aria-describedby={describedby} aria-invalid={!!problem} bind:value={name} />
      {/snippet}
    </Field>
    <Field label={t("Opis (niewymagany)")}>
      {#snippet children(id, describedby)}
        <input {id} maxlength="300" aria-describedby={describedby} bind:value={description} />
      {/snippet}
    </Field>
    <fieldset>
      <legend>{t("Kto zobaczy projekt")}</legend>
      <label><input type="radio" bind:group={isPrivate} value={true} /> {t("Prywatny: tylko Ty i osoby, które zaprosisz")}</label>
      <label><input type="radio" bind:group={isPrivate} value={false} /> {t("Publiczny: każdy w internecie")}</label>
    </fieldset>
    <div>
      <Button kind="primary" type="submit" disabled={!!github.busy || !name || !!problem}>
        <Icon name="upload" size={16} /> {t("Utwórz repozytorium i wyślij")}
      </Button>
    </div>
  </form>
</section>

<style>
  form {
    display: grid;
    gap: 14px;
    margin-top: 12px;
    max-width: 560px;
  }
  fieldset {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 4px;
    font-weight: 600;
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
