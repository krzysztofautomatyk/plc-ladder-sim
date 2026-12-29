// Writes the colours and icons of the IBM Carbon Design System that the window uses:
//
//   npm run carbon      (after an update of @carbon/themes or @carbon/icons, or a change of the lists below)
//
// - src/app/styles/carbon-themes.css: Gray 10 (light) and Gray 100 (dark) as `--cds-*`,
//   and the colours of the PLC, chosen from the palette of Carbon.
// - src/shared/components/icons/carbon.ts: the paths of the icons.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { colors } from "@carbon/colors";
import { buttonTokens, g10, g100 } from "@carbon/themes";

const root = fileURLToPath(new URL("..", import.meta.url));
const NOTE = "Written by scripts/carbon.mjs from the packages of IBM Carbon. Do not edit.";

/** Tokens of Carbon that base.css and the views use. */
const TOKENS = [
  "background", "backgroundHover", "layer01", "layer02", "layerHover01", "layerSelected01", "layerSelectedInverse", "layerAccent01",
  "field02", "fieldHover02", "borderSubtle00", "borderSubtle01", "borderStrong01", "borderInteractive",
  "textPrimary", "textSecondary", "textHelper", "textPlaceholder", "textDisabled", "textOnColor", "textOnColorDisabled", "textInverse", "textError",
  "iconPrimary", "iconSecondary", "linkPrimary", "linkPrimaryHover", "highlight", "focus", "focusInset",
  "interactive", "supportError", "supportSuccess", "supportWarning", "supportCautionMajor", "supportInfo",
  "overlay", "shadow",
];

/** Buttons are component tokens, which the package gives apart from the themes. */
const BUTTONS = [
  "buttonPrimary", "buttonPrimaryHover", "buttonSecondary", "buttonSecondaryHover", "buttonTertiary",
  "buttonTertiaryHover", "buttonDangerPrimary", "buttonDangerSecondary", "buttonDangerHover", "buttonDisabled",
];

/** What Carbon has no token for: [light, dark] from its palette. */
const PLC = {
  "accent-text": ["blue-70", "blue-30"],
  "accent-soft": ["blue-20", "blue-90"],
  "green-soft": ["green-10", "green-90"],
  "green-text": ["green-70", "green-30"],
  "red-soft": ["red-10", "red-100"],
  "red-text": ["red-70", "red-30"],
  "amber-soft": ["yellow-10", "yellow-90"],
  "amber-text": ["yellow-70", "yellow-20"],
  purple: ["purple-60", "purple-40"],
  "purple-soft": ["purple-10", "purple-90"],
  rail: ["gray-80", "gray-50"],
  wire: ["gray-80", "gray-50"],
  "wire-hot": ["green-50", "green-40"],
  "coil-on": ["blue-60", "blue-50"],
  // The bar at the top: a tone of its own, so that it stands apart from the panels and tabs below without being loud.
  header: ["blue-10", "gray-100"],
  "header-hover": ["blue-20", "gray-80"],
  "header-active": ["blue-20", "gray-80"],
  "header-line": ["blue-30", "gray-60"],
  "header-text": ["gray-100", "gray-10"],
  "header-off": ["gray-50", "gray-60"],
  "header-run": ["green-60", "green-40"],
  "header-stop": ["red-60", "red-40"],
  "s7-ob": ["purple-70", "purple-40"],
  "s7-fb": ["blue-60", "blue-40"],
  "s7-fc": ["green-60", "green-40"],
  "s7-db": ["teal-60", "teal-40"],
  "s7-udt": ["orange-60", "orange-40"],
  "s7-mark": ["yellow-20", "yellow-70"],
  "s7-mark-text": ["yellow-90", "yellow-10"],
};

const kebab = (name) => name.replace(/([a-z])([A-Z0-9])/g, "$1-$2").replace(/(\d)(\d)$/, "$1$2").toLowerCase();

function color(name) {
  const [, hue, grade] = name.match(/^(.+)-(\d+)$/);
  const value = colors[hue]?.[grade];
  if (!value) throw new Error(`Carbon has no colour ${name}`);
  return value;
}

/** The arrow of a list, as a background; a picture cannot read a variable. */
const arrow = (fill) =>
  `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='${fill.replace("#", "%23")}' d='M8 11 3 6 3.7 5.3 8 9.6 12.3 5.3 13 6z'/%3E%3C/svg%3E")`;

function block(theme, at, indent) {
  const lines = [`color-scheme: ${at ? "dark" : "light"};`];
  for (const name of TOKENS) {
    if (!theme[name]) throw new Error(`Carbon has no token ${name}`);
    lines.push(`--cds-${kebab(name)}: ${theme[name]};`);
  }
  for (const name of BUTTONS) lines.push(`--cds-${kebab(name)}: ${buttonTokens[name][at ? "g100" : "g10"]};`);
  for (const [name, values] of Object.entries(PLC)) lines.push(`--${name}: ${color(values[at])};`);
  lines.push(`--select-arrow: ${arrow(theme.iconPrimary)};`);
  return lines.map((line) => indent + line).join("\n");
}

export function themes() {
  return `/* ${NOTE} */
:root {
${block(g10, 0, "  ")}
}

:root[data-theme="dark"] {
${block(g100, 1, "  ")}
}

@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) {
${block(g100, 1, "    ")}
  }
}
`;
}

/** Our name of an icon and the one of Carbon: https://carbondesignsystem.com/elements/icons/library/ */
const ICONS = {
  folder: "folder", "folder-open": "folder--open", file: "document", star: "star", "star-filled": "star--filled",
  plus: "add", minus: "subtract", search: "search", save: "save", open: "folder--open", undo: "undo", redo: "redo",
  play: "play--filled--alt", stop: "stop--filled--alt", eye: "view", cpu: "chip", bot: "bot", table: "table",
  sparkles: "magic-wand", swap: "arrows--horizontal", activity: "activity", help: "help", settings: "settings",
  "chevron-down": "chevron--down", "chevron-right": "chevron--right", "chevron-left": "chevron--left", x: "close",
  more: "overflow-menu--horizontal", sidebar: "side-panel--open", mail: "email", map: "map", tag: "tag",
  memory: "data--base", download: "download", upload: "upload", edit: "edit", trash: "trash-can", copy: "copy",
  warning: "warning--alt", info: "information", check: "checkmark", dock: "right-panel--open", undock: "launch",
  refresh: "renew", clock: "time", terminal: "terminal", zap: "flash", pin: "pin", printer: "printer", lock: "locked",
  maximize: "maximize", wifi: "wifi", layers: "layers", grid: "grid", "file-plus": "document--add", floppy: "save",
  "arrow-up": "arrow--up", "arrow-down": "arrow--down", monitor: "screen", sun: "sun", moon: "moon",
  network: "network--4", keyboard: "keyboard", github: "logo--github", compare: "compare",
};

/** All icons are drawn on 32 x 32; circles and the like become part of the markup. */
export function icons() {
  const rows = Object.entries(ICONS).map(([name, carbon]) => {
    const svg = readFileSync(join(root, "node_modules/@carbon/icons/svg/32", `${carbon}.svg`), "utf8");
    const inner = svg
      .replace(/^[\s\S]*?<svg[^>]*>|<\/svg>\s*$/g, "")
      .replace(/<(title|style|defs)[\s\S]*?<\/\1>/g, "")
      .replace(/<rect[^>]*(_Transparent_Rectangle_|fill="none"|fill:none|class="cls-1")[^>]*(\/>|><\/rect>)/g, "")
      .replace(/ (id|data-name|class)="[^"]*"/g, "")
      .replace(/\s+/g, " ")
      .trim();
    return `  ${JSON.stringify(name)}: ${JSON.stringify(inner)},`;
  });
  return `// ${NOTE}
export const ICONS = {
${rows.join("\n")}
} as const;
`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  writeFileSync(join(root, "src/app/styles/carbon-themes.css"), themes());
  writeFileSync(join(root, "src/shared/components/icons/carbon.ts"), icons());
}
