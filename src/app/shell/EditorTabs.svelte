<script lang="ts">
  /** The row of open editors: click, drag, pin, close with the middle button. */
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import { t } from "../../shared/i18n/index.svelte";
  import { tabOrder } from "./tabOrder.svelte";
  import { editorTabs, type TabItem } from "./tabs.svelte";

  let menu = $state.raw<MenuRequest | null>(null);
  let draggedTab = $state("");
  let dropAt = $state<{ key: string; behind: boolean } | null>(null);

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
  onwheel={(e) => {
    if (!e.deltaX) e.currentTarget.scrollLeft += e.deltaY;
  }}
>
  {#each editorTabs.list as tab (tab.key)}
    <div
      role="tab"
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
      aria-selected={editorTabs.isActive(tab)}
      tabindex="0"
      title={tab.label}
      onclick={() => editorTabs.activate(tab)}
      onkeydown={(e) => {
        if (e.target !== e.currentTarget) return;
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          editorTabs.activate(tab);
        }
      }}
    >
      <span class="tab-ico"><Icon name={tab.icon} size={13} /></span>
      <span class="tab-label">{tab.label}</span>
      {#if tab.dirty}<span class="tab-dot" title={t("Unsaved edits")}></span>{/if}
      {#if tabOrder.isPinned(tab.key)}
        <button
          type="button"
          class="tab-close"
          aria-label={t("Odepnij {0}", tab.label)}
          title={t("Przypięta. Kliknij, aby odpiąć")}
          onclick={(e) => {
            e.stopPropagation();
            tabOrder.pin(tab.key, false);
          }}
        >
          <Icon name="pin" size={11} />
        </button>
      {:else if tab.closable}
        <button
          type="button"
          class="tab-close"
          aria-label={t("Close {0}", tab.label)}
          title={t("Close {0}", tab.label)}
          onclick={(e) => editorTabs.close(e, tab)}
        >
          <Icon name="x" size={11} />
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
    <Icon name="plus" size={15} />
  </button>
</div>

{#if menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/if}
