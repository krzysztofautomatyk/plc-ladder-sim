<script lang="ts">
  /** The GSD files that the devices of the project use. */
  import Button from "../../../shared/components/Button.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { api } from "../../../shared/ipc/api";
  import { plc } from "../../../shared/stores/plc.svelte";
  import DevicePicture from "./DevicePicture.svelte";
  import { mirror } from "../mirror.svelte";
  import type { GsdFacts } from "../../../shared/types/mirror";

  let files = $state.raw<GsdFacts[] | null>(null);
  let error = $state("");
  $effect(() => {
    void api.tiaGsd(mirror.id).then((res) => {
      if (res.ok) files = res.data ?? [];
      else error = res.error ?? "";
    });
  });
  const users = (name: string) => mirror.devices.filter((d) => d.device.type.toLowerCase().includes(name.toLowerCase()));

  async function save() {
    const res = await api.tiaSaveGsd(mirror.id);
    if (!res.ok) plc.problem = t("Nie zapisano plików GSD: {0}", res.error);
    else if (res.data) plc.message = t("Pliki GSD zapisane w {0}", res.data);
  }
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("GSD files")}</h1>
    <p>{t("Opisy urządzeń innych producentów, których używa ten projekt. Są zapisane razem z importem.")}</p>
  </div>
  <div class="tia-actions">
    <Button disabled={!files?.length} onclick={save}><Icon name="download" size={16} /> {t("Zapisz pliki GSD…")}</Button>
  </div>
</div>
<div class="list">
  {#if error}<p class="none">{error}</p>
  {:else if !files}<p class="none">{t("Wczytywanie…")}</p>
  {:else if !files.length}<p class="none">{t("Ten projekt nie używa plików GSD albo nie ma ich na tym komputerze.")}</p>{/if}
  {#each files ?? [] as f (f.name)}
    {@const own = users(f.name)}
    <section>
      <DevicePicture model={own[0]?.picture ?? ""} size={72} />
      <div>
        <h2>{f.vendor || "GSD"} {f.family}</h2>
        <p>{f.text}</p>
        <p class="muted">{f.files.join(", ")}</p>
        <p>
          {#each own as d (d.name)}<button type="button" onclick={() => mirror.openDevice(d.name)}>{d.name}</button>{/each}
        </p>
      </div>
    </section>
  {/each}
</div>

<style>
  .list {
    padding: 14px 16px;
    display: grid;
    gap: 12px;
  }
  section {
    display: flex;
    gap: 16px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  h2 {
    margin: 0;
    font-size: 14px;
  }
  p {
    margin: 4px 0 0;
    font-size: 14px;
  }
  .muted,
  .none {
    color: var(--text-muted);
  }
  section button {
    margin-right: 10px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    cursor: pointer;
  }
</style>
