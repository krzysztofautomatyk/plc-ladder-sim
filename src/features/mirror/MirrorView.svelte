<script lang="ts">
  /** What is open of the imported project. */
  import { t } from "../../shared/i18n/index.svelte";
  import BlockView from "./blocks/BlockView.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { saveProjectNow } from "../projects/projectActions";
  import DeviceView from "./hardware/DeviceView.svelte";
  import { labelOf, mirror } from "./mirror.svelte";
  import CallTree from "./blocks/CallTree.svelte";
  import GsdView from "./hardware/GsdView.svelte";
  import NetworkView from "./blocks/NetworkView.svelte";
  import PictureDefs from "./blocks/PictureDefs.svelte";
  import TopologyView from "./hardware/TopologyView.svelte";
  import HmiView from "./HmiView.svelte";
  import IoView from "./hardware/IoView.svelte";
  import PrintDialog from "./printing/PrintDialog.svelte";
  import { printing } from "./printing/printing.svelte";
  import ReportView from "./ReportView.svelte";
  import SearchDialog from "./SearchDialog.svelte";
  import SimBar from "../sim7/SimBar.svelte";
  import HmiPage from "../hmi/HmiPage.svelte";
  import SignalsPage from "../sim7/SignalsPage.svelte";
  import PlantView from "../sim7/PlantView.svelte";
  import SimView from "../sim7/SimView.svelte";
  import TableView from "./data/TableView.svelte";
  import ToolsView from "../tia/ToolsView.svelte";
  import { languageName } from "./texts";
  import { refreshImport } from "../tia/refresh";
  import { tia } from "../tia/tia.svelte";
  import { withMod } from "../../shared/lib/keys";

  const active = $derived(mirror.active);
  let paper = $state<HTMLElement>();
  // Another tab begins at its top, and not where the one before was scrolled to.
  $effect(() => {
    void active;
    paper?.scrollTo(0, 0);
  });
  const blocks = $derived((mirror.index?.cpus ?? []).flatMap((c) => c.items).filter((i) => i.kind === "block"));
  const roots = $derived(blocks.filter((i) => i.class === "OB").sort((a, b) => a.number - b.number));
  const shown = $derived(active.startsWith("item:") ? mirror.items.get(Number(active.slice(5))) : undefined);
  const ofPanel = $derived(!!shown && !["block", "system", "type", "tags", "watch"].includes(shown.kind));
  const refused = $derived(blocks.filter((i) => i.error).length);
</script>

<PictureDefs />
{#if mirror.searching && mirror.index}<SearchDialog onClose={() => (mirror.searching = false)} />{/if}
<PrintDialog />
<div class="lad-paper" bind:this={paper}>
  {#if mirror.index}
    <div class="tools">
      <button type="button" class="find" onclick={() => (mirror.searching = true)}><Icon name="search" size={13} /> {t("Szukaj w całym projekcie…")} <kbd>{withMod("F")}</kbd></button>
      {#if mirror.languages.length > 1}
        <label title={t("Język komentarzy i tytułów")}>
          {t("Komentarze")}
          <select value={mirror.language} onchange={(e) => mirror.speak(e.currentTarget.value)}>
            {#each mirror.languages as l (l)}<option value={l}>{languageName(l)}</option>{/each}
          </select>
        </label>
      {/if}
      <label title={t("Na przykład %I12.3 przed nazwą tagu")}><input type="checkbox" bind:checked={mirror.addresses} /> {t("Adresy")}</label>
      <button type="button" class="tia-btn" disabled={!!tia.busy || !mirror.index.path} title={t("Pobiera z TIA Portal tylko to, co się zmieniło")} onclick={() => void refreshImport(false, false)}><Icon name="refresh" size={13} /> {t("Odśwież zmienione")}</button>
      <button type="button" class="tia-btn" onclick={() => (printing.asking = true)}><Icon name="printer" size={13} /> {t("Drukuj / PDF…")}</button>
    </div>
  {/if}
  {#if mirror.index}<SimBar />{/if}
  {#if mirror.changes}
    {@const c = mirror.changes}
    <div class="done" role="status">
      <Icon name="check" size={18} />
      <div>
        <strong>{t("Import odświeżony: {0} zmienionych, {1} nowych, {2} usuniętych", c.changed.length, c.added.length, c.removed.length)}</strong>
        {#if c.changed.length + c.added.length + c.removed.length}<span>{[...c.changed, ...c.added, ...c.removed.map((r) => t("usunięty {0}", r))].slice(0, 30).join(", ")}{c.changed.length + c.added.length + c.removed.length > 30 ? "…" : ""}</span>{/if}
      </div>
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => void saveProjectNow()}>{t("Zapisz projekt…")}</button>
      <button type="button" class="tia-btn" aria-label={t("Zamknij")} onclick={() => (mirror.changes = null)}>×</button>
    </div>
  {:else if mirror.fresh && mirror.index}
    <div class="done" role="status">
      <Icon name="check" size={18} />
      <div>
        <strong>{t("Zaimportowano „{0}” do projektu „{1}”", mirror.index.name, plc.projectName)}</strong>
        <span>
          {t("{0} urządzeń, {1} bloków{2}. Wszystko jest w drzewie po lewej.", mirror.devices.length, blocks.length, refused ? t(", z czego {0} bez zawartości (kłódka w drzewie)", refused) : "")}
        </span>
      </div>
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => void saveProjectNow()}>{t("Zapisz projekt…")}</button>
      <button type="button" class="tia-btn" onclick={() => mirror.open({ key: "net", label: t("Devices & networks") })}>{t("Urządzenia")}</button>
      <button type="button" class="tia-btn" onclick={() => mirror.open({ key: "topology", label: t("Topology") })}>{t("Topologia")}</button>
      <button type="button" class="tia-btn" aria-label={t("Zamknij")} onclick={() => (mirror.fresh = false)}>×</button>
    </div>
  {/if}
  {#if !mirror.index}
    <p class="none">{mirror.error || t("Wczytywanie importu z TIA Portal…")}</p>
  {:else if active === "net"}<NetworkView />
  {:else if active === "topology"}<TopologyView />
  {:else if active === "gsd"}<GsdView />
  {:else if active === "io"}<IoView />
  {:else if active === "report"}<ReportView />
  {:else if active === "sim"}<SimView />
  {:else if active === "signals"}<SignalsPage />
  {:else if active === "visual"}<HmiPage />
  {:else if active === "plant"}<PlantView />
  {:else if active === "tools"}<ToolsView />
  {:else if active.startsWith("table:")}{#key active}<TableView name={active.slice(6)} />{/key}
  {:else if active === "calls"}
    <div class="tia-page-header">
      <div>
        <h1>{t("Call structure")}</h1>
        <p>{t("Kto kogo wywołuje, od OB w dół. Kliknij blok, aby wejść do niego z całą ścieżką.")}</p>
      </div>
    </div>
    <div class="structure">
      {#each roots as ob (ob.id)}
        <div>
          <button type="button" class="s7-ob" onclick={() => mirror.openItem(ob)}>{labelOf(ob)}</button>
          <CallTree of={ob.id} />
        </div>
      {/each}
    </div>
  {:else if active.startsWith("dev:")}<DeviceView name={active.slice(4)} />
  {:else if active.startsWith("item:")}
    {#key active}{#if ofPanel}<HmiView id={Number(active.slice(5))} />{:else}<BlockView id={Number(active.slice(5))} />{/if}{/key}
  {:else}<p class="none">{t("Wybierz coś w drzewie projektu.")}</p>{/if}
</div>

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
    align-items: center;
    padding: 6px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card-2);
    font-size: 12px;
  }
  .tools label {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .find {
    display: flex;
    flex: 1;
    gap: 8px;
    align-items: center;
    min-width: 220px;
    padding: 5px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    color: var(--text-muted);
    font: inherit;
    cursor: text;
  }
  .find kbd {
    margin-left: auto;
  }
  .done {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    padding: 12px 16px;
    background: var(--green-soft);
    border-bottom: 1px solid var(--green);
    color: var(--green-text);
    font-size: 12.5px;
  }
  .done div {
    flex: 1;
    min-width: 260px;
    display: grid;
    gap: 2px;
  }
  .structure {
    padding: 12px 16px 24px;
    display: grid;
    gap: 10px;
    font-size: 12.5px;
  }
  .structure button {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }
  .none {
    padding: 16px;
    color: var(--text-muted);
  }
</style>
