<script lang="ts">
  /** One field for the whole import: blocks, networks, variables, comments, addresses, devices. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon, { type IconName } from "../../shared/components/Icon.svelte";
  import { api } from "../../shared/ipc/api";
  import { titleOf } from "./hardware/hardware";
  import { labelOf, mirror } from "./mirror.svelte";
  import type { MirrorHit } from "../../shared/types/mirror";

  let { onClose }: { onClose: () => void } = $props();

  let text = $state("");
  let hits = $state.raw<MirrorHit[] | null>(null);
  let at = $state(0);
  let asked = 0;

  const KINDS: Record<string, { title: string; icon: IconName }> = $derived({
    device: { title: t("Urządzenia"), icon: "cpu" },
    block: { title: t("Bloki, typy i ekrany"), icon: "layers" },
    tag: { title: t("Tagi i adresy"), icon: "tag" },
    member: { title: t("Zmienne w DB"), icon: "table" },
    network: { title: t("Tytuły i komentarze sieci"), icon: "file" },
    text: { title: t("Kod SCL i STL"), icon: "terminal" },
    screen: { title: t("Elementy ekranów HMI"), icon: "monitor" },
  });

  interface Row {
    kind: string;
    text: string;
    more: string;
    where: string;
    go: () => void;
  }
  const words = $derived(text.toLowerCase().split(/\s+/).filter(Boolean));
  const rows = $derived.by<Row[]>(() => {
    if (!hits) return [];
    const devices = mirror.devices
      .filter((d) => {
        const all = `${titleOf(d)} ${d.order} ${d.nodes.map((n) => `${n.address} ${n.pnName}`).join(" ")}`.toLowerCase();
        return words.every((w) => all.includes(w));
      })
      .slice(0, 40)
      .map((d): Row => ({ kind: "device", text: titleOf(d), more: d.nodes[0]?.address ?? "", where: "", go: () => mirror.openDevice(d.name) }));
    const found = hits.map((h): Row => {
      const item = mirror.items.get(h.item);
      return {
        kind: h.kind,
        text: h.text || t("(bez tytułu)"),
        more: h.more.split("\n")[0]!,
        where: item ? `${h.kind === "block" ? labelOf(item).slice(item.name.length) : labelOf(item)}${h.network ? t(", sieć {0}", h.network) : ""}` : "",
        go: () => {
          if (!item) return;
          mirror.openItem(item);
          if (h.network) mirror.goal = { item: item.id, network: h.network };
          if (h.kind === "member") mirror.select(h.text, true);
          else if (h.kind === "tag" && item.kind === "tags") mirror.select(`"${h.text}"`, true);
        },
      };
    });
    const order = Object.keys(KINDS);
    return [...devices, ...found].sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind));
  });

  $effect(() => {
    const wanted = text.trim();
    const mine = ++asked;
    if (wanted.length < 2) {
      hits = null;
      return;
    }
    // Not after every letter: a large project has a hundred thousand names.
    const timer = setTimeout(async () => {
      const res = await api.tiaMirrorSearch(mirror.id, wanted, mirror.language);
      if (mine !== asked) return;
      hits = res.ok ? (res.data ?? []) : [];
      at = 0;
    }, 160);
    return () => clearTimeout(timer);
  });

  function run(row: Row | undefined) {
    if (!row) return;
    onClose();
    row.go();
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") at = Math.min(rows.length - 1, at + 1);
    else if (e.key === "ArrowUp") at = Math.max(0, at - 1);
    else return;
    e.preventDefault();
    document.getElementById(`hit-${at}`)?.scrollIntoView({ block: "nearest" });
  }
</script>

<Dialog title={t("Szukaj w projekcie {0}", mirror.index?.name ?? '')} width={820} {onClose} onSubmit={() => run(rows[at])}>
  <div class="body">
    <input
      data-autofocus
      type="search"
      placeholder={t("Zmienna, blok, komentarz, adres %I12.3, urządzenie, IP…")}
      aria-label={t("Szukaj w całym projekcie")}
      autocomplete="off"
      spellcheck="false"
      bind:value={text}
      onkeydown={key}
    />
    <div class="hits" role="listbox" aria-label={t("Wyniki")}>
      {#each rows as row, i (i)}
        {#if row.kind !== rows[i - 1]?.kind}<p class="kind">{KINDS[row.kind]?.title ?? row.kind}</p>{/if}
        <button type="button" id="hit-{i}" role="option" aria-selected={i === at} class:at={i === at} onclick={() => run(row)}>
          <Icon name={KINDS[row.kind]?.icon ?? "file"} size={16} />
          <strong>{row.text}</strong>
          <span>{row.more}</span>
          <small>{row.where}</small>
        </button>
      {/each}
      {#if hits && !rows.length}<p class="none">{t("Nic nie pasuje do „{0}”.", text)}</p>{/if}
      {#if !hits}<p class="none">{t("Wpisz co najmniej dwie litery. Kilka słów zawęża wynik, a komentarze są szukane we wszystkich językach.")}</p>{/if}
    </div>
  </div>
  {#snippet footer()}
    <span class="none">{t("↑ ↓ wybór · Enter otwiera")}</span>
    <Button onclick={onClose}>{t("Zamknij")}</Button>
  {/snippet}
</Dialog>

<style>
  .body {
    display: grid;
    gap: 10px;
    font-size: 14px;
  }
  input {
    width: 100%;
    min-height: 34px;
    font-size: 14px;
  }
  .hits {
    height: 420px;
    overflow: auto;
  }
  .kind {
    margin: 10px 0 4px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .hits button {
    display: grid;
    grid-template-columns: 16px minmax(180px, 1.2fr) 1.4fr auto;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 5px 8px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .hits strong,
  .hits span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hits span,
  .hits small,
  .none {
    color: var(--text-muted);
  }
  .at,
  .hits button:hover {
    background: var(--accent-soft) !important;
  }
</style>
