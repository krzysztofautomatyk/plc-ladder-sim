<script lang="ts">
  /** The members with everything inside them, and the way from each one to its parent. */
  import { tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import Icon from "../../shared/components/Icon.svelte";
  import { childrenOf, roots, rows, wayTo, type TreeNode } from "./dbTree";
  import { within } from "../sim7/live";
  import { s7 } from "../sim7/s7.svelte";
  import SimValue from "../sim7/SimValue.svelte";
  import { mirror } from "./mirror.svelte";
  import { touches } from "./operands";
  import type { MirrorMember } from "./types";

  let {
    sections,
    path,
    title,
    startLabel,
  }: {
    sections: { name: string; members: MirrorMember[] }[];
    /** `"DB".` or `#`; empty for a data type, whose members are no variables. */
    path: string;
    title: string;
    startLabel: string;
  } = $props();

  const open = new SvelteSet<string>();
  let current = $state("");
  let bar = $state(0);
  let search = $state("");
  let table = $state<HTMLElement>();

  /** Members of a type of the project, which is loaded when it is needed. */
  function resolve(name: string): MirrorMember[] | null | undefined {
    const item = mirror.byName.get(name.toLowerCase());
    if (!item || item.error || item.kind === "system") return null;
    const body = mirror.item(item.id)?.body;
    if (!body) {
      queueMicrotask(() => void mirror.load(item.id));
      return undefined;
    }
    return body.sections.filter((s) => s.name !== "Temp" && s.name !== "Constant" && s.name !== "Return").flatMap((s) => s.members);
  }

  const tops = $derived(sections.map((s) => ({ name: s.name, nodes: roots(s.members, path) })));
  const all = $derived(tops.flatMap((t) => t.nodes));
  const wanted = $derived(search.trim().toLowerCase());
  const shown = $derived(
    tops.map((t) => ({
      name: t.name,
      rows: rows(t.nodes, open, resolve).filter(({ node }) => !wanted || `${node.key} ${node.type} ${node.member.comment ?? ""}`.toLowerCase().includes(wanted)),
    })),
  );
  /** Values of the simulated CPU, for what is unfolded. */
  const sim = $derived(s7.on && !!path);
  const nameOf = (n: TreeNode) => within(n.key, s7.instance);
  $effect(() => {
    if (sim) return s7.want(shown.flatMap((s) => s.rows.map((r) => nameOf(r.node))));
  });
  const flat = $derived(shown.flatMap((s) => s.rows.map((r) => r.node)));
  const way = $derived(current ? wayTo(current, all, resolve) : []);
  const typeName = (type: string) => type.match(/"([^"]+)"/)?.[1] ?? "";

  // A marked variable is brought into sight, however deep it is.
  $effect(() => {
    const { selected } = mirror;
    if (!selected || !path) return;
    const found = wayTo(selected, all, resolve);
    if (!found.length) return;
    for (const n of found.slice(0, -1)) open.add(n.key);
    void show(found.at(-1)!.key);
  });

  async function show(key: string) {
    current = key;
    await tick();
    table?.querySelector(`[data-key="${CSS.escape(key)}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function toggle(n: TreeNode) {
    if (open.has(n.key)) open.delete(n.key);
    else open.add(n.key);
    current = n.key;
  }

  /** One level more of everything, or nothing but the first one. */
  function expand() {
    for (const { node } of shown.flatMap((s) => s.rows)) if (node.inner && (childrenOf(node, resolve)?.length ?? 1) <= 60) open.add(node.key);
  }

  function key(e: KeyboardEvent) {
    const at = flat.findIndex((n) => n.key === current);
    const n = flat[at];
    if (e.key === "ArrowDown") void show(flat[Math.min(flat.length - 1, at + 1)]?.key ?? "");
    else if (e.key === "ArrowUp") void show(flat[Math.max(0, at - 1)]?.key ?? "");
    else if (e.key === "ArrowRight" && n?.inner) {
      if (open.has(n.key)) void show(flat[at + 1]?.key ?? n.key);
      else open.add(n.key);
    } else if (e.key === "ArrowLeft" && n) {
      if (open.has(n.key)) open.delete(n.key);
      else if (n.parent) void show(n.parent);
    } else if (e.key === "Enter" && n && path) mirror.select(n.key);
    else return;
    e.preventDefault();
  }
</script>

<div class="bar" bind:clientHeight={bar}>
  <nav aria-label="Położenie w strukturze">
    <button type="button" class="tia-btn" disabled={way.length < 2} title="Do rodzica (strzałka w lewo)" onclick={() => void show(way.at(-2)!.key)}>
      <Icon name="arrow-up" size={13} /> Rodzic
    </button>
    <button type="button" class="step" onclick={() => (current = "")}>{title}</button>
    {#each way as n, i (n.key)}
      <span>›</span><button type="button" class="step" class:last={i === way.length - 1} onclick={() => void show(n.key)}>{n.name}</button>
    {/each}
  </nav>
  <input type="search" placeholder="Szukaj w rozwiniętych…" aria-label="Szukaj zmiennej" bind:value={search} />
  <button type="button" class="tia-btn" onclick={expand}>Rozwiń poziom</button>
  <button type="button" class="tia-btn" disabled={!open.size} onclick={() => open.clear()}>Zwiń wszystko</button>
</div>
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="tia-table-wrap" style:--head-top="{38 + bar}px" bind:this={table} tabindex="0" role="region" aria-label="Zmienne" onkeydown={key}>
  <table class="tia-table">
    <thead>
      <tr><th>Name</th><th>Data type</th>{#if sim}<th>Wartość teraz</th>{/if}<th>{startLabel}</th><th>Retain</th><th>Accessible</th><th>Writable</th><th>Visible</th><th>Setpoint</th><th>Comment</th></tr>
    </thead>
    <tbody>
      {#each shown as s (s.name)}
        {#if s.name !== "None"}<tr class="section"><td colspan={sim ? 10 : 9}>{s.name}</td></tr>{/if}
        {#each s.rows as { node: n, loading } (n.key)}
          {@const type = typeName(n.type)}
          {@const no = n.member.no ?? ""}
          <tr data-key={n.key} class:current={current === n.key} class:chosen={!!path && touches(n.key, mirror.selected) && n.key.length >= mirror.selected.length} class:above={!!path && touches(n.key, mirror.selected) && n.key.length < mirror.selected.length} onclick={() => (current = n.key)}>
            <td>
              <span class="name" style:padding-left="{n.depth * 18}px">
                {#each { length: n.depth } as _, i (i)}<i style:left="{i * 18 + 7}px"></i>{/each}
                {#if n.inner}
                  <button type="button" class="fold" aria-label={open.has(n.key) ? `Zwiń ${n.name}` : `Rozwiń ${n.name}`} aria-expanded={open.has(n.key)} onclick={() => toggle(n)}>
                    <span class:shut={!open.has(n.key)}><Icon name="chevron-down" size={12} /></span>
                  </button>
                {:else}<span class="flat"></span>{/if}
                {#if path}<button type="button" class="member" title="Zaznacz {n.key} wszędzie" onclick={() => mirror.select(n.key)}>{n.name}</button>
                {:else}<span class="member">{n.name}</span>{/if}
                {#if loading}<small>wczytywanie…</small>{/if}
              </span>
            </td>
            <td>
              {#if type && mirror.byName.has(type.toLowerCase())}
                <button type="button" class="type" title="Otwórz definicję {type}" onclick={() => mirror.goTo(type)}>{n.type}</button>
              {:else}{n.type}{/if}
            </td>
            {#if sim}<td><SimValue name={nameOf(n)} /></td>{/if}
            <td><code>{n.start}</code></td>
            <td class="tick">{n.member.retain ? "✓" : ""}</td>
            <td class="tick">{no.includes("a") ? "" : "✓"}</td>
            <td class="tick">{no.includes("w") ? "" : "✓"}</td>
            <td class="tick">{no.includes("v") ? "" : "✓"}</td>
            <td class="tick">{n.member.setpoint ? "✓" : ""}</td>
            <td>{mirror.tr(n.member.comment)}</td>
          </tr>
        {/each}
      {/each}
    </tbody>
  </table>
</div>

<style>
  .bar {
    position: sticky;
    top: 38px;
    z-index: 4;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    padding: 8px 16px;
    background: var(--bg-card);
    border-bottom: 1px solid var(--border-subtle);
    font-size: 12px;
  }
  nav {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    align-items: center;
  }
  nav span {
    color: var(--text-muted);
  }
  input {
    width: 180px;
  }
  button:not(.tia-btn) {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .step {
    color: var(--accent-text) !important;
  }
  .step:hover,
  button.member:hover,
  .type:hover {
    text-decoration: underline;
  }
  .last {
    font-weight: 700;
  }
  .name {
    position: relative;
    display: flex;
    gap: 4px;
    align-items: center;
  }
  /* Lines from a parent down to its children. */
  .name i {
    position: absolute;
    top: -6px;
    bottom: -6px;
    width: 1px;
    background: var(--border);
  }
  .fold span {
    display: inline-flex;
  }
  .shut {
    transform: rotate(-90deg);
  }
  .flat {
    width: 12px;
  }
  .type {
    color: var(--s7-udt) !important;
  }
  .tick {
    text-align: center;
  }
  .section td {
    font-weight: 700;
    background: var(--bg-card-2);
  }
  .current td {
    background: var(--bg-active);
  }
  .chosen td {
    background: var(--s7-mark);
    color: var(--s7-mark-text);
  }
  /* What the marked variable is in. */
  .above td:first-child {
    box-shadow: inset 3px 0 var(--s7-mark);
    font-weight: 600;
  }
  small {
    color: var(--text-muted);
  }
</style>
