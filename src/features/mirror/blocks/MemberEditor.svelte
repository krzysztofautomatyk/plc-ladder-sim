<script lang="ts">
  /** The interface of a block, the variables of a data block or the members of a data type. */
  import { t } from "../../../shared/i18n/index.svelte";
  import type { MirrorBody, MirrorMember } from "../../../shared/types/mirror";

  let { body, change }: { body: MirrorBody; change: (body: MirrorBody, kind?: string) => void } = $props();
  const TYPES = ["Bool", "Int", "DInt", "Real", "Word", "DWord", "Byte", "Time", "String", t("Array[0..9] of Int"), "Struct", "IEC_TIMER", "TON_TIME", "CTU_INT", "R_TRIG", "DTL", "UInt", "LReal", "Char", "Time_Of_Day", "Date_And_Time"];

  const put = (section: number, work: (members: MirrorMember[]) => MirrorMember[], kind = "") =>
    change({ ...body, sections: body.sections.map((s, i) => (i === section ? { ...s, members: work(s.members) } : s)) }, kind);
  const edit = (section: number, at: number, more: Partial<MirrorMember>) => put(section, (all) => all.map((m, i) => (i === at ? { ...m, ...more } : m)), `m${section}.${at}.${Object.keys(more)[0]}`);
  function add(section: number) {
    put(section, (all) => {
      let n = all.length + 1;
      while (all.some((m) => m.name.toLowerCase() === `zmienna_${n}`)) n += 1;
      return [...all, { name: `Zmienna_${n}`, type: "Bool" }];
    });
  }
  const twice = (all: MirrorMember[], name: string) => all.filter((m) => m.name.toLowerCase() === name.toLowerCase()).length > 1;
</script>

<datalist id="types">{#each TYPES as t (t)}<option value={t}></option>{/each}</datalist>
<table class="tia-table">
  <thead><tr><th>{t("Name")}</th><th>{t("Data type")}</th><th>{t("Start value")}</th><th>{t("Comment")}</th><th></th></tr></thead>
  <tbody>
    {#each body.sections as s, i (s.name)}
      <tr class="section"><td colspan="4">{s.name === "None" ? t("Members") : s.name}</td><td><button type="button" class="tia-btn" aria-label={t("Dodaj zmienną w {0}", s.name)} onclick={() => add(i)}>+</button></td></tr>
      {#each s.members as m, n (n)}
        <tr>
          <td><input aria-label={t("Nazwa")} class:wrong={!m.name.trim() || twice(s.members, m.name)} value={m.name} oninput={(e) => edit(i, n, { name: e.currentTarget.value })} /></td>
          <td><input aria-label={t("Typ {0}", m.name)} list="types" value={m.type} onchange={(e) => edit(i, n, { type: e.currentTarget.value.trim() })} /></td>
          <td><input aria-label={t("Wartość startowa {0}", m.name)} value={m.start ?? ""} oninput={(e) => edit(i, n, { start: e.currentTarget.value || undefined })} /></td>
          <td><input aria-label={t("Komentarz {0}", m.name)} value={m.comment ?? ""} oninput={(e) => edit(i, n, { comment: e.currentTarget.value || undefined })} /></td>
          <td><button type="button" class="tia-btn" aria-label={t("Usuń {0}", m.name)} onclick={() => put(i, (all) => all.filter((_, k) => k !== n))}>×</button></td>
        </tr>
      {/each}
    {/each}
  </tbody>
</table>

<style>
  input {
    width: 100%;
    min-width: 90px;
    border-color: transparent;
    background: transparent;
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  input:hover,
  input:focus {
    border-color: var(--border-strong);
    background: var(--bg-card);
  }
  .wrong {
    border-color: var(--red);
  }
  .section td {
    font-weight: 700;
    background: var(--bg-card-2);
  }
</style>
