<script lang="ts">
  /** The row of open editors: click, drag, pin, close with the middle button. */
  import { tick } from "svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import { onTabKey } from "../../shared/components/tabKeys";
  import { t } from "../../shared/i18n/index.svelte";
  import { say } from "../../shared/stores/announce.svelte";
  import { tabOrder } from "./tabOrder.svelte";
  import { editorTabs, type TabItem } from "./tabs.svelte";

  let menu = $state.raw<MenuRequest | null>(null);
  let draggedTab = $state("");
  let dropAt = $state<{ key: string; behind: boolean } | null>(null);

  /** The tab that Tab stops at: the open one, or the first when the view has no tab. */
  const stop = $derived(editorTabs.list.find((tab) => editorTabs.isActive(tab)) ?? editorTabs.list[0]);

  function showMenu(e: MouseEvent, tab: TabItem) {
    e.preventDefault();
    e.stopPropagation();
    menu = { x: e.clientX, y: e.clientY, label: tab.label, sections: editorTabs.menuOf(tab) };
  }

  function overTab(e: DragEvent, tab: TabItem) {
    if (!draggedTab) return;
    e.preventDefault();
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    dropAt = { key: tab.key, behind: e.clientX > box.left + box.width / 2 };
  }

  /** Delete closes the tab; Alt+Shift with an arrow moves it, as dragging does. */
  async function onKey(e: KeyboardEvent, tab: TabItem) {
    const by = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (e.altKey && e.shiftKey && by) {
      e.preventDefault();
      e.stopPropagation();
      const keys = editorTabs.list.map((one) => one.key);
      const target = keys[keys.indexOf(tab.key) + by];
      if (!target) return;
      const button = e.currentTarget as HTMLElement;
      tabOrder.move(keys, tab.key, target, by > 0);
      await tick();
      button.focus();
      say(t("{0}: miejsce {1} z {2}", tab.label, editorTabs.list.findIndex((one) => one.key === tab.key) + 1, keys.length));
    } else if (e.key === "Delete" && tab.closable && !tabOrder.isPinned(tab.key)) {
      e.preventDefault();
      e.stopPropagation();
      editorTabs.close(e, tab);
    }
  }

  function dropTab(e: DragEvent) {
    e.preventDefault();
    if (draggedTab && dropAt) tabOrder.move(editorTabs.list.map((t) => t.key), draggedTab, dropAt.key, dropAt.behind);
    draggedTab = "";
    dropAt = null;
  }
</script>

<div
  class="editor-tabs"
  role="tablist"
  tabindex="-1"
  aria-label={t("Open editors")}
  onkeydown={(e) => onTabKey(e, (i) => editorTabs.activate(editorTabs.list[i]!))}
  onwheel={(e) => {
    if (!e.deltaX) e.currentTarget.scrollLeft += e.deltaY;
  }}
>
  {#each editorTabs.list as tab (tab.key)}
    <!-- The tab and its × are two controls side by side: one inside the other cannot be reached by a reader. -->
    <div
      role="presentation"
      class="editor-tab"
      class:active={editorTabs.isActive(tab)}
      class:pinned={tabOrder.isPinned(tab.key)}
      class:dragged={draggedTab === tab.key}
      class:drop-before={dropAt?.key === tab.key && !dropAt.behind && draggedTab !== tab.key}
      class:drop-behind={dropAt?.key === tab.key && dropAt.behind && draggedTab !== tab.key}
      draggable="true"
      ondragstart={(e) => {
        draggedTab = tab.key;
        e.dataTransfer?.setData("text/plain", tab.label);
      }}
      ondragover={(e) => overTab(e, tab)}
      ondrop={dropTab}
      ondragend={() => ((draggedTab = ""), (dropAt = null))}
      oncontextmenu={(e) => showMenu(e, tab)}
      onauxclick={(e) => {
        if (e.button === 1) editorTabs.close(e, tab);
      }}
    >
      <button
        type="button"
        role="tab"
        class="tab-main"
        id={editorTabs.isActive(tab) ? "open-editor" : undefined}
        aria-selected={editorTabs.isActive(tab)}
        aria-controls={editorTabs.isActive(tab) ? "editor-panel" : undefined}
        aria-label={[tab.label, tab.dirty && t("Unsaved edits"), tabOrder.isPinned(tab.key) && t("przypięta")].filter(Boolean).join(", ")}
        tabindex={tab === stop ? 0 : -1}
        title={tab.label}
        onclick={() => editorTabs.activate(tab)}
        onkeydown={(e) => onKey(e, tab)}
      >
        <span class="tab-ico"><Icon name={tab.icon} size={16} /></span>
        <span class="tab-label">{tab.label}</span>
        {#if tab.dirty}<span class="tab-dot" title={t("Unsaved edits")}></span>{/if}
      </button>
      {#if tabOrder.isPinned(tab.key)}
        <button
          type="button"
          class="tab-close"
          tabindex={tab === stop ? 0 : -1}
          aria-label={t("Odepnij {0}", tab.label)}
          title={t("Przypięta. Kliknij, aby odpiąć")}
          onclick={() => tabOrder.pin(tab.key, false)}
        >
          <Icon name="pin" size={12} />
        </button>
      {:else if tab.closable}
        <button
          type="button"
          class="tab-close"
          tabindex={tab === stop ? 0 : -1}
          aria-label={t("Close {0}", tab.label)}
          title={t("Close {0}", tab.label)}
          onclick={(e) => editorTabs.close(e, tab)}
        >
          <Icon name="x" size={12} />
        </button>
      {/if}
    </div>
  {/each}
  <button
    type="button"
    class="editor-tab-add"
    title={t("New PLC program")}
    aria-label={t("New PLC program")}
    onclick={() => editorTabs.add()}
  >
    <Icon name="plus" size={16} />
  </button>
</div>

{#if menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/if}
