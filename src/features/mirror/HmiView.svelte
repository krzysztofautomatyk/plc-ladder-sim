<script lang="ts">
  /** Something of a panel: a screen, its tags, alarms, a text list or a connection. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { api } from "../../shared/ipc/api";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tiaErrorText } from "../tia/tia.svelte";
  import { alarmBit, operandOf } from "./hmi";
  import { labelOf, mirror } from "./mirror.svelte";
  import type { MirrorTag, MirrorThing } from "../../shared/types/mirror";
  import UsesPanel from "./blocks/UsesPanel.svelte";

  let { id }: { id: number } = $props();
  const head = $derived(mirror.items.get(id));
  const body = $derived(mirror.item(id)?.body);
  const panel = $derived((mirror.index?.panels ?? []).find((p) => p.items.some((i) => i.id === id)));
  const tables = $derived((panel?.items ?? []).filter((i) => i.kind === "hmitags"));
  $effect(() => {
    void mirror.load(id);
    // The links of a screen or an alarm go over the tags of the panel.
    for (const tag of tables) void mirror.load(tag.id);
  });
  const tags = $derived(
    new Map(tables.flatMap((tag) => (mirror.item(tag.id)?.body?.tags ?? []).map((tag): [string, MirrorTag] => [tag.name.toLowerCase(), tag]))),
  );
  const linkOf = (tag: string) => tags.get(tag.toLowerCase())?.link ?? "";

  const TITLES: Record<string, string> = {
    screen: t("Ekran"),
    popup: t("Okno"),
    template: t("Szablon"),
    hmitags: t("Zmienne HMI"),
    alarms: t("Alarmy HMI"),
    textlist: t("Lista tekstów"),
    connection: t("Połączenie"),
  };

  let search = $state("");
  let room = $state(0);
  let chosenZoom = $state(0);
  /** The whole screen fits, until the user wants it otherwise. */
  const zoom = $derived(chosenZoom || Math.min(1.5, Math.max(0.2, (room - 24) / (body?.screen?.width || 1280))));
  let thing = $state.raw<MirrorThing | null>(null);
  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const rows = $derived(
    (body?.tags ?? []).filter((tag) => {
      const all = `${tag.name} ${tag.comment} ${tag.link ?? ""} ${tag.address}`.toLowerCase();
      return words.every((w) => all.includes(w));
    }),
  );
  const MOST = 1500;

  /** The block of an absolute address such as `%DB93.DBD4`. */
  function dbOf(address: string) {
    const number = Number(address.match(/^%?DB(\d+)\./)?.[1]);
    return [...mirror.items.values()].find((i) => i.kind === "block" && i.number === number && i.class?.endsWith("DB"));
  }

  /** Marks the variable in the program and opens its block. */
  function follow(operand: string) {
    const block = operand.match(/^"([^"]+)"\./)?.[1];
    if (block) mirror.goTo(block);
    mirror.select(operand, true);
  }

  async function addAlarms() {
    const res = await api.tiaMirrorAlarms(mirror.id, panel?.name ?? "");
    if (!res.ok) plc.message = t("Nie dodano alarmów: {0}", tiaErrorText(res.error ?? ""));
    else if (res.data) {
      mirror.take(res.data.id, res.data.mirror, { added: [], changed: [], removed: [] });
      mirror.changes = null;
      const own = mirror.index?.panels?.find((p) => p.name === panel?.name)?.items.find((i) => i.kind === "alarms");
      if (own) mirror.openItem(own);
    }
  }
  /** The objects of WinCC itself; everything else is a faceplate, drawn as a plate with its name. */
  const PARTS = /^(Button|TextField|IOField|Symbolic|Rectangle|Graphic|DateTime|Bar|Slider|Switch|Alarm|Recipe|User|Trend)/;
  const paint = (colour: string | undefined, other: string) => colour || other;
</script>

{#snippet plcLink(operand: string)}
  {#if operand}<button type="button" class="link" title={t("Pokaż w programie")} onclick={() => follow(operand)}><code>{operand}</code></button>{:else}<span class="muted">{t("wewnętrzna")}</span>{/if}
{/snippet}

{#if !head}
  <p class="empty">{t("Tego obiektu nie ma w imporcie.")}</p>
{:else}
  <div class="tia-page-header">
    <div>
      <h1><Icon name="monitor" size={15} /> {head.name}</h1>
      <p>{TITLES[head.kind] ?? head.kind} · {panel?.device}{body?.screen ? ` · ${body.screen.width} × ${body.screen.height}` : ""}{body?.screen?.template ? t(" · szablon {0}", body.screen.template) : ""}</p>
    </div>
    <div class="tia-actions">
      {#if body?.screen}
        <button type="button" class="tia-btn" aria-label={t("Pomniejsz")} onclick={() => (chosenZoom = Math.max(0.2, zoom - 0.1))}>−</button>
        <button type="button" class="tia-btn" aria-label={t("Powiększ")} onclick={() => (chosenZoom = Math.min(2, zoom + 0.1))}>+</button>
      {:else if body?.tags}<input type="search" placeholder={t("Filtruj…")} aria-label={t("Filtruj")} bind:value={search} />{/if}
      <button type="button" class="tia-btn" title={t("W TIA Portal: HMI alarms → Export. Openness nie udostępnia alarmów panelu.")} onclick={addAlarms}>
        <Icon name="upload" size={13} /> {t("Wczytaj alarmy z Excela…")}
      </button>
    </div>
  </div>
  {#if head.error}<p class="empty">{head.error}</p>
  {:else if !body}<p class="empty">{mirror.error || t("Wczytywanie…")}</p>
  {:else if body.screen}
    {@const s = body.screen}
    <div class="screen">
      <div class="canvas" bind:clientWidth={room}>
        <svg width={s.width * zoom} height={s.height * zoom} viewBox="0 0 {s.width || 1} {s.height || 1}" role="img" aria-label={t("Ekran {0}", head.name)}>
          <rect width={s.width} height={s.height} fill={paint(s.back, "#d5d9dc")} />
          {#each s.things as tag, i (i)}
            {@const size = Math.min(tag.size || 13, Math.max(8, tag.height || 13))}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g role="button" tabindex="-1" class:picked={thing === tag} class:live={!!(tag.tags?.length || tag.opens?.length)} onclick={() => (thing = tag)}>
              {#if tag.points && tag.kind === "Polygon"}<polygon points={tag.points} fill={paint(tag.back, "none")} stroke="#8b959c" />
              {:else if tag.points}<polyline points={tag.points} fill="none" stroke={paint(tag.fore, "#3a4248")} stroke-width="2" />
              {:else if /^(Circle|Ellipse)/.test(tag.kind)}<ellipse cx={tag.x + tag.width / 2} cy={tag.y + tag.height / 2} rx={tag.width / 2} ry={tag.height / 2} fill={paint(tag.back, "none")} stroke="#8b959c" />
              {:else}
                <rect x={tag.x} y={tag.y} width={Math.max(1, tag.width)} height={Math.max(1, tag.height)} fill={paint(tag.back, PARTS.test(tag.kind) ? "#eef0f1" : "#dbe6ef")} fill-opacity={PARTS.test(tag.kind) ? 1 : 0.55} stroke={tag.kind === "TextField" ? "none" : "#8b959c"} />
              {/if}
              {#if tag.text || /IOField|Symbolic/.test(tag.kind) || (!PARTS.test(tag.kind) && !tag.points && !/^(Circle|Ellipse|Line)/.test(tag.kind))}
                <text x={tag.x + tag.width / 2} y={tag.y + tag.height / 2 + size / 3} text-anchor="middle" font-size={size} fill={paint(tag.fore, "#1f262b")}
                  >{mirror.tr(tag.text) || (/IOField|Symbolic/.test(tag.kind) ? "000.0" : tag.kind)}</text
                >
              {/if}
              <title>{tag.name} ({tag.kind}){tag.tags?.length ? `: ${tag.tags.join(", ")}` : ""}</title>
            </g>
          {/each}
        </svg>
      </div>
      <aside>
        {#if thing}
          <strong>{thing.name}</strong>
          <p>{thing.kind}{thing.text ? ` · ${mirror.tr(thing.text)}` : ""}</p>
          {#each thing.tags ?? [] as tag (tag)}
            <p class="tag"><b>{tag}</b>{@render plcLink(operandOf(linkOf(tag)))}</p>
          {:else}<p class="muted">{t("Nie używa żadnej zmiennej.")}</p>{/each}
          {#each thing.opens ?? [] as name (name)}
            {@const screen = panel?.items.find((i) => i.name === name && ["screen", "popup"].includes(i.kind))}
            <p>{t("Otwiera ekran")} {#if screen}<button type="button" class="link" onclick={() => mirror.openItem(screen)}>{name}</button>{:else}{name}{/if}</p>
          {/each}
        {:else}<p class="muted">{t("Kliknij element ekranu, aby zobaczyć jego zmienne i przejść do DB. Podgląd pokazuje układ i teksty, bez grafik.")}</p>{/if}
      </aside>
    </div>
  {:else if body.tags}
    <div class="tia-table-wrap">
      <table class="tia-table">
        {#if head.kind === "alarms"}
          <thead><tr><th>{t("ID")}</th><th>{t("Tekst alarmu")}</th><th>{t("Klasa")}</th><th>{t("Zmienna HMI")}</th><th>{t("Bit w sterowniku")}</th></tr></thead>
          <tbody>
            {#each rows.slice(0, MOST) as tag, i (i)}
              <tr><td>{tag.name}</td><td>{mirror.tr(tag.comment)}</td><td>{tag.type}</td><td>{tag.link ? `${tag.link}${tag.address ? t(", bit {0}", tag.address) : ""}` : ""}</td><td>{@render plcLink(alarmBit(linkOf(tag.link ?? ""), tag.address))}</td></tr>
            {/each}
          </tbody>
        {:else if head.kind === "textlist"}
          <thead><tr><th>{t("Wartość")}</th><th>{t("Tekst")}</th></tr></thead>
          <tbody>{#each rows as tag, i (i)}<tr><td>{tag.name}</td><td>{mirror.tr(tag.comment)}</td></tr>{/each}</tbody>
        {:else}
          <thead><tr><th>{t("Zmienna HMI")}</th><th>{t("Typ")}</th><th>{t("Połączenie")}</th><th>{t("Zmienna w sterowniku")}</th><th>{t("Komentarz")}</th></tr></thead>
          <tbody>
            {#each rows.slice(0, MOST) as tag, i (i)}
              <tr><td>{tag.name}</td><td>{tag.type}</td><td>{tag.more ?? ""}</td><td>{#if !tag.link && tag.address}{@const db = dbOf(tag.address)}{#if db}<button type="button" class="link" title={t("Otwórz {0}", labelOf(db))} onclick={() => mirror.openItem(db)}><code>{tag.address}</code></button>{:else}<code>{tag.address}</code>{/if}{:else}{@render plcLink(operandOf(tag.link ?? ""))}{/if}</td><td>{mirror.tr(tag.comment)}</td></tr>
            {/each}
          </tbody>
        {/if}
      </table>
      {#if rows.length > MOST}<p class="muted">{t("Widać pierwsze {0} z {1}. Zawęź listę filtrem.", MOST, rows.length)}</p>{/if}
    </div>
  {:else}
    <div class="tia-table-wrap">
      <table class="tia-table"><tbody>{#each Object.entries(body.facts) as [key, value] (key)}<tr><td>{key}</td><td>{value}</td></tr>{:else}<tr><td>{t("Brak danych.")}</td></tr>{/each}</tbody></table>
    </div>
  {/if}
{/if}
<UsesPanel />

<style>
  .screen {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 270px;
    gap: 14px;
    padding: 14px 16px;
    font-size: 12.5px;
  }
  .canvas {
    min-width: 0;
    overflow: auto;
  }
  svg {
    box-sizing: content-box;
    border: 10px solid #3a4248;
    border-radius: 8px;
    font-family: Arial, sans-serif;
  }
  .live {
    cursor: pointer;
  }
  .live:hover rect,
  .picked rect {
    stroke: var(--accent);
    stroke-width: 3;
  }
  aside {
    align-self: start;
    position: sticky;
    top: 50px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-card);
    overflow-wrap: anywhere;
  }
  .tag {
    display: grid;
    gap: 2px;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .muted,
  .empty {
    color: var(--text-muted);
  }
  .empty {
    padding: 14px 16px;
  }
</style>
