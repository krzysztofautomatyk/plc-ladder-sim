<script lang="ts">
  /** A new project of TIA Portal with the program that is open here. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "./tia.svelte";

  const FAMILIES = [
    {
      name: "S7-1500",
      cpus: [
        { order: "6ES7 511-1AK02-0AB0/V2.9", name: "CPU 1511-1 PN" },
        { order: "6ES7 513-1AL02-0AB0/V2.9", name: "CPU 1513-1 PN" },
        { order: "6ES7 515-2AM02-0AB0/V2.9", name: "CPU 1515-2 PN" },
      ],
    },
    {
      name: "S7-1200",
      cpus: [
        { order: "6ES7 212-1AE40-0XB0/V4.5", name: "CPU 1212C DC/DC/DC" },
        { order: "6ES7 214-1AG40-0XB0/V4.5", name: "CPU 1214C DC/DC/DC" },
        { order: "6ES7 215-1AG40-0XB0/V4.5", name: "CPU 1215C DC/DC/DC" },
      ],
    },
  ];

  let name = $state(untrack(() => plc.projectName.replace(/[\\/:*?"<>|.]/g, "_")));
  let order = $state(FAMILIES[0]!.cpus[0]!.order);
  let version = $state<number | null>(null);
  const versions = $derived(tia.status?.installed.map((i) => i.version) ?? []);
  const chosen = $derived(version ?? versions[0] ?? null);
  const networks = $derived(plc.programs.reduce((n, p) => n + p.program.rungs.length, 0));
  const ready = $derived(!tia.busy && !!name.trim() && !!tia.folder.trim() && chosen !== null);

  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!ready || chosen === null) return;
    const done = await tia.create(plc.tiaProject(), chosen, tia.folder, name, "PLC_1", order);
    if (done && tia.beside) await tia.sideBySide(true);
  }
</script>

{#if !tia.result}
  <form class="card" onsubmit={create}>
    <h2>{t("Nowy projekt w TIA Portal")}</h2>
    <p class="what">
      <Icon name="layers" size={16} />
      <span>
        {t("Trafi do niego program")} <strong>{plc.projectName}</strong>{t(": bloki {0}, sieci {1}, tagi {2}.", plc.programs.length, networks, plc.symbols.length)}
      </span>
    </p>
    {#if networks === 0}
      <p class="notice">{t("Ten program jest jeszcze pusty. Możesz utworzyć projekt i dosłać program później.")}</p>
    {/if}
    <div class="grid">
      <label>{t("Nazwa projektu")} <input bind:value={name} maxlength="80" required /></label>
      <label>
        {t("Sterownik")}
        <select bind:value={order}>
          {#each FAMILIES as family (family.name)}
            <optgroup label={family.name}>
              {#each family.cpus as cpu (cpu.order)}<option value={cpu.order}>{cpu.name}</option>{/each}
            </optgroup>
          {/each}
        </select>
      </label>
      <label class="wide">{t("Folder")} <input bind:value={tia.folder} required spellcheck="false" /></label>
      {#if versions.length > 1}
        <label>
          {t("Wersja TIA Portal")}
          <select value={chosen} onchange={(e) => (version = Number(e.currentTarget.value))}>
            {#each versions as v (v)}<option value={v}>V{v}</option>{/each}
          </select>
        </label>
      {/if}
    </div>
    <label class="check">
      <input type="checkbox" bind:checked={tia.beside} />
      <span>{t("Po utworzeniu otwórz projekt w TIA Portal i ustaw okna obok siebie")}</span>
    </label>
    <div class="row">
      <Button type="submit" kind="primary" class="big" disabled={!ready}>
        <Icon name="file-plus" size={16} /> {t("Utwórz projekt")}
      </Button>
      <span class="muted">{t("Trwa 1–2 minuty. Postęp zobaczysz poniżej.")}</span>
    </div>
  </form>
{/if}

<style>
  .what {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 12px;
  }
  .grid label {
    display: grid;
    gap: 5px;
    font-weight: 600;
  }
  .grid input,
  .grid select {
    min-height: 34px;
    font-size: 14px;
    font-weight: 400;
  }
  .wide {
    grid-column: 1 / -1;
  }
</style>
