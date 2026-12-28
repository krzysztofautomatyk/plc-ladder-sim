<script lang="ts">
  /** One consistent stroke-icon set (inline SVG, currentColor). */
  export type IconName =
    | "folder"
    | "folder-open"
    | "file"
    | "star"
    | "star-filled"
    | "plus"
    | "minus"
    | "search"
    | "save"
    | "open"
    | "undo"
    | "redo"
    | "play"
    | "stop"
    | "eye"
    | "cpu"
    | "bot"
    | "table"
    | "sparkles"
    | "swap"
    | "activity"
    | "help"
    | "settings"
    | "chevron-down"
    | "chevron-right"
    | "chevron-left"
    | "x"
    | "more"
    | "sidebar"
    | "mail"
    | "map"
    | "tag"
    | "memory"
    | "download"
    | "upload"
    | "edit"
    | "trash"
    | "copy"
    | "warning"
    | "info"
    | "check"
    | "dock"
    | "undock"
    | "refresh"
    | "clock"
    | "terminal"
    | "zap"
    | "pin"
    | "printer"
    | "lock"
    | "maximize"
    | "wifi"
    | "layers"
    | "grid"
    | "file-plus"
    | "floppy"
    | "arrow-up"
    | "arrow-down"
    | "monitor"
    | "sun"
    | "moon";

  interface Props {
    name: IconName;
    size?: number;
    stroke?: number;
    class?: string;
  }

  let { name, size = 16, stroke = 1.75, class: className = "" }: Props = $props();

  const icons: Record<IconName, string[]> = {
    folder: ["M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],
    "folder-open": [
      "M3 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v1H5.4a2 2 0 0 0-1.9 1.4L2 17.5V7z",
      "M3.5 19l1.9-7.2A2 2 0 0 1 7.3 10.5H21l-1.9 6.8A2 2 0 0 1 17.2 19H3.5z",
    ],
    file: ["M6 3h8l4 4v14H6z", "M14 3v4h4"],
    star: ["M12 3.2l2.7 5.5 6.1.9-4.4 4.3 1 6.1L12 17.1 6.6 20l1-6.1L3.2 9.6l6.1-.9z"],
    "star-filled": [
      "M12 3.2l2.7 5.5 6.1.9-4.4 4.3 1 6.1L12 17.1 6.6 20l1-6.1L3.2 9.6l6.1-.9z",
    ],
    plus: ["M12 5v14", "M5 12h14"],
    minus: ["M5 12h14"],
    search: ["M10.8 17.5a6.7 6.7 0 1 0 0-13.4 6.7 6.7 0 0 0 0 13.4z", "M15.7 15.7L20.5 20.5"],
    save: ["M5 3h11l3 3v15H5z", "M8 3v5h7V3", "M8 21v-7h8v7"],
    open: ["M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],
    undo: ["M9 7L4 12l5 5", "M4 12h9a6 6 0 0 1 6 6"],
    redo: ["M15 7l5 5-5 5", "M20 12h-9a6 6 0 0 0-6 6"],
    play: ["M7 5l12 7-12 7z"],
    stop: ["M6 6h12v12H6z"],
    eye: ["M2.5 12s3.5-6.5 9.5-6.5S21.5 12 21.5 12s-3.5 6.5-9.5 6.5S2.5 12 2.5 12z", "M12 14.6a2.6 2.6 0 1 0 0-5.2 2.6 2.6 0 0 0 0 5.2z"],
    cpu: ["M7 7h10v10H7z", "M4 9h3M4 15h3M17 9h3M17 15h3M9 4v3M15 4v3M9 17v3M15 17v3"],
    bot: ["M5 8h14v10H5z", "M9 12h.01M15 12h.01", "M12 5v3", "M9 16h6", "M3 11v4M21 11v4"],
    table: ["M4 5h16v14H4z", "M4 10h16M4 15h16M10 5v14"],
    sparkles: ["M12 3l1.7 4.5L18 9.2l-4.3 1.7L12 15.4l-1.7-4.5L6 9.2l4.3-1.7z", "M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"],
    swap: ["M5 8h14", "M15 4l4 4-4 4", "M19 16H5", "M9 12l-4 4 4 4"],
    activity: ["M3 12h4l2.5-6 5 12L17 12h4"],
    help: ["M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z", "M9.6 9.2a2.6 2.6 0 1 1 4.2 2.1c-.9.6-1.8 1.2-1.8 2.7", "M12 17h.01"],
    settings: ["M12 15.3a3.3 3.3 0 1 0 0-6.6 3.3 3.3 0 0 0 0 6.6z", "M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-1.7 1.7-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V20h-2.4v-.2a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1-1.7-1.7.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H4v-2.4h.2a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.9l-.1-.1 1.7-1.7.1.1a1.7 1.7 0 0 0 1.9.3h.1a1.7 1.7 0 0 0 1-1.5V4h2.4v.2a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1 1.7 1.7-.1.1a1.7 1.7 0 0 0-.3 1.9v.1a1.7 1.7 0 0 0 1.5 1h.2v2.4h-.2a1.7 1.7 0 0 0-1.5 1z"],
    "chevron-down": ["M6 9l6 6 6-6"],
    "chevron-right": ["M9 6l6 6-6 6"],
    "chevron-left": ["M15 6l-6 6 6 6"],
    x: ["M6 6l12 12", "M18 6L6 18"],
    more: ["M6 12h.01M12 12h.01M18 12h.01"],
    sidebar: ["M4 5h16v14H4z", "M9 5v14"],
    mail: ["M3 6h18v12H3z", "M3 7l9 6 9-6"],
    map: ["M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2z", "M9 4v14M15 6v14"],
    tag: ["M3 12l9-9h7v7l-9 9z", "M16.5 7.5h.01"],
    memory: ["M6 5h12v14H6z", "M9 9h6v6H9z", "M3 8h3M3 16h3M18 8h3M18 16h3"],
    download: ["M12 4v11", "M7 10l5 5 5-5", "M4 20h16"],
    upload: ["M12 16V5", "M7 10l5-5 5 5", "M4 20h16"],
    edit: ["M4 20h4l11-11-4-4L4 16z", "M14 5l4 4"],
    trash: ["M4 7h16", "M9 7V4h6v3", "M6 7l1 13h10l1-13", "M10 11v6M14 11v6"],
    copy: ["M8 8h12v12H8z", "M4 16V4h12"],
    warning: ["M12 3l10 18H2z", "M12 9v5", "M12 17h.01"],
    info: ["M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z", "M12 11v5", "M12 8h.01"],
    check: ["M4 12l5 5L20 6"],
    dock: ["M4 5h16v14H4z", "M14 5v14"],
    undock: ["M5 8h12v11H5z", "M8 5h11v3", "M18 5l3-3"],
    refresh: ["M20 12a8 8 0 1 1-2.3-5.7", "M20 4v4h-4"],
    clock: ["M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z", "M12 7v5l3 2"],
    terminal: ["M4 5h16v14H4z", "M8 9l3 3-3 3", "M13 15h3"],
    pin: ["M12 17v5", "M9 3h6l-1 7 4 4H6l4-4z"],
    printer: ["M6 9V3h12v6", "M6 18H4a1 1 0 0 1-1-1v-6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v6a1 1 0 0 1-1 1h-2", "M6 14h12v7H6z"],
    zap: ["M13 2L4 14h6l-1 8 9-12h-6z"],
    lock: ["M6 11h12v9H6z", "M8 11V8a4 4 0 0 1 8 0v3"],
    maximize: ["M4 9V4h5", "M20 9V4h-5", "M4 15v5h5", "M20 15v5h-5"],
    wifi: ["M4 9a12 12 0 0 1 16 0", "M7 12.5a7.5 7.5 0 0 1 10 0", "M10 16a3 3 0 0 1 4 0", "M12 19h.01"],
    layers: ["M12 3l9 5-9 5-9-5z", "M3 12l9 5 9-5", "M3 16l9 5 9-5"],
    grid: ["M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z"],
    "file-plus": ["M6 3h8l4 4v14H6z", "M14 3v4h4", "M12 11v6M9 14h6"],
    floppy: ["M5 3h11l3 3v15H5z", "M8 3v5h7V3", "M8 21v-7h8v7"],
    "arrow-up": ["M12 19V5", "M6 11l6-6 6 6"],
    "arrow-down": ["M12 5v14", "M6 13l6 6 6-6"],
    monitor: ["M4 5h16v11H4z", "M9 20h6", "M12 16v4"],
    sun: ["M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z", "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"],
    moon: ["M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z"],
  };

  const paths = $derived(icons[name] ?? icons.file);
  const filled = $derived(name === "star-filled" || name === "play" || name === "stop");
</script>

<svg
  class="icon {className}"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each paths as d}
    <path {d} />
  {/each}
</svg>

<style>
  .icon {
    display: inline-block;
    flex-shrink: 0;
    vertical-align: middle;
  }
</style>
