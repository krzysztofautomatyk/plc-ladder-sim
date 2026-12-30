// Automated E2E smoke/regression suite (Playwright Core + system Chrome/Chromium).
//
//   npm run test:e2e
//
// It builds and serves the real production bundle (Vite preview) with the
// browser mock backend, then drives the UI: project switching/isolation, persist
// last project, Main entry point and cycle detection/fix, Watch/Force
// Edycja/Praca, columns 1–10, dock/float/hide and Light/Dark/System themes.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { hardToReadInProject } from "./e2e-contrast.mjs";
import { checkAccess } from "./e2e-access.mjs";
import { checkGithub } from "./e2e-github.mjs";
import { checkShortcuts } from "./e2e-shortcuts.mjs";
import { checkFormats, checkStep7 } from "./e2e-step7.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const PORT = Number(process.env.E2E_PORT ?? 4180);
const BASE = `http://127.0.0.1:${PORT}/`;

function findBrowser() {
  const candidates = [
    process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE,
    process.env.CHROME_PATH,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/opt/google/chrome/chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
  ].filter(Boolean);
  return candidates.find((p) => existsSync(p));
}

async function waitForServer(url, timeoutMs = 15000) {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    try {
      const res = await fetch(url);
      if (res.ok) return;
    } catch {
      // not ready yet
    }
    await sleep(150);
  }
  throw new Error(`preview server did not start at ${url}`);
}

const steps = [];
function check(condition, message) {
  if (!condition) throw new Error(`E2E assertion failed: ${message}`);
  steps.push(message);
}

const viteBin = `${root}/node_modules/vite/bin/vite.js`;
const server = spawn(process.execPath, [viteBin, "preview", "--host", "127.0.0.1", "--port", String(PORT), "--strictPort"], {
  cwd: root,
  stdio: ["ignore", "pipe", "pipe"],
});
let serverLog = "";
server.stdout.on("data", (d) => (serverLog += d));
server.stderr.on("data", (d) => (serverLog += d));

let browser;
let failure = null;
const consoleErrors = [];
const pageErrors = [];

try {
  await waitForServer(BASE);
  const executablePath = findBrowser();
  if (!executablePath) {
    throw new Error(
      "no Chrome/Chromium found; set PLAYWRIGHT_CHROMIUM_EXECUTABLE to run E2E",
    );
  }
  browser = await chromium.launch({ executablePath, headless: true });
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  page.on("pageerror", (e) => pageErrors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error" && !m.text().includes("favicon")) consoleErrors.push(m.text());
  });

  await page.goto(BASE, { waitUntil: "load" });
  // "source" shows the texts of the code, so the checks do not depend on the language of the computer.
  await page.evaluate(() => {
    localStorage.clear();
    localStorage.setItem("plc-sim-language", "source");
  });
  await page.reload({ waitUntil: "load" });
  await page.locator(".fav-item").first().waitFor();

  // ── Startup and favorites ────────────────────────────────────────────────
  const favorites = await page.locator(".fav-item .fav-name").allTextContents();
  check(favorites.length === 3, "fresh workspace shows 3 favorite starter projects");
  check(
    favorites.some((n) => n.includes("Transport 5 Stations")) &&
      favorites.some((n) => n.includes("Water_Tank_Dual_Pump")) &&
      favorites.some((n) => n.includes("Demo Start Stop")),
    "favorite projects are Transport, Water Tank and Demo",
  );
  const startup = await page.evaluate(() => {
    const n = performance.getEntriesByType("navigation")[0];
    return {
      domContentLoadedMs: Math.round(n.domContentLoadedEventEnd),
      loadMs: Math.round(n.loadEventEnd),
      domNodes: document.getElementsByTagName("*").length,
      heapMB: performance.memory
        ? Number((performance.memory.usedJSHeapSize / 1048576).toFixed(2))
        : null,
    };
  });

  // ── Project switching + isolation + persistence ──────────────────────────
  await page.locator(".fav-item", { hasText: "Transport 5 Stations" }).click();
  await page.locator(".nav-project-heading strong", { hasText: "Transport 5 Stations" }).waitFor();
  const transportPrograms = await page.locator(".nav-group").first().locator(".nav-item .nav-label").allTextContents();
  check(
    ["Main", "Transport", "Operator", "Auxiliary"].every((n) => transportPrograms.includes(n)),
    "Transport project lists Main + Transport + Operator + Auxiliary",
  );
  check(
    (await page.locator('.wf-tabs [role="tab"]').allTextContents()).some((t) => t.includes("Line — Full")),
    "Transport project has its own Watch/Force table",
  );

  // One-click switch to Demo: different program set, then back to Transport.
  const switchStart = Date.now();
  await page.locator(".fav-item", { hasText: "Demo Start Stop" }).click();
  await page.locator(".nav-project-heading strong", { hasText: "Demo Start Stop" }).waitFor();
  const switchMeasured = Date.now() - switchStart;
  const demoPrograms = await page.locator(".nav-group").first().locator(".nav-item .nav-label").allTextContents();
  check(
    demoPrograms.includes("Main") && demoPrograms.includes("Demo_Start_Stop") && !demoPrograms.includes("Transport"),
    "Demo project is isolated from Transport programs",
  );
  await page.locator(".fav-item", { hasText: "Transport 5 Stations" }).click();
  await page.locator(".nav-project-heading strong", { hasText: "Transport 5 Stations" }).waitFor();
  check(
    (await page.locator(".nav-group").first().locator(".nav-item .nav-label").allTextContents()).includes("Transport"),
    "switching back restores the Transport project",
  );

  // Reload restores the last project + favorites from the persisted workspace.
  await page.reload({ waitUntil: "load" });
  await page.locator(".nav-project-heading strong", { hasText: "Transport 5 Stations" }).waitFor();
  check(
    (await page.locator(".fav-item").count()) === 3,
    "last project and favorites survive a reload",
  );

  // ── Main entry point + call graph cycle detect/fix ───────────────────────
  const navProgram = (name) =>
    page.locator(".nav-item").filter({ has: page.locator(".nav-label", { hasText: new RegExp(`^${name}$`) }) });
  await navProgram("Main").click();
  await page.locator(".main-view").waitFor();
  const mainText = await page.locator(".main-view").innerText();
  check(
    mainText.includes("ENTRY POINT") &&
      mainText.includes("Transport") &&
      mainText.includes("Operator") &&
      mainText.includes("Auxiliary"),
    "Main view shows mandatory entry point and real called programs",
  );

  // Create cycle: Operator → Transport (Main already calls Transport).
  const callsDialog = page.getByRole("dialog", { name: /^Wywołania programu/ });
  const closeCalls = () => callsDialog.getByRole("button", { name: "Gotowe" }).click();
  async function openCalls(programName) {
    await navProgram(programName).click();
    await page.locator(".editor-toolbar button", { hasText: "Wywołania" }).click();
    await callsDialog.waitFor();
  }
  async function toggleCall(targetName) {
    await callsDialog.locator(".call-pick", { hasText: targetName }).first().click();
  }
  await openCalls("Operator");
  await toggleCall("Transport");
    await closeCalls();

  // Transport → Operator closes the cycle.
  await openCalls("Transport");
  await toggleCall("Operator");
  await callsDialog.locator(".call-errors", { hasText: "wywołują się w kółko" }).waitFor();
  check(true, "Program Calls dialog detects a cyclic call");
  await closeCalls();

  await navProgram("Main").click();
  await page.locator(".graph-errors", { hasText: "Cyclic call" }).waitFor();
  check(true, "Main view displays the call graph error");
  await page.locator("[data-command=start]").click();
  await page.locator(".toast-message", { hasText: /Cyclic call|Program not loaded/ }).waitFor();
  check(
    (await page.locator(".statusbar").innerText()).includes("PLC: STOP"),
    "PLC refuses RUN for a cyclic call graph",
  );

  // Fix the cycle: remove both extra calls.
  await openCalls("Transport");
  await toggleCall("Operator");
  await closeCalls();
  await openCalls("Operator");
  await toggleCall("Transport");
  await closeCalls();
  await navProgram("Main").click();
  await page.locator(".main-view").waitFor();
  check((await page.locator(".graph-errors").count()) === 0, "fixing calls clears Main graph errors");

  // ── Watch / Force: Edycja/Praca, columns 1–10, dock/float/hide ──────────
  const watch = page.locator(".watch-dock .wf-view");
  const modes = await page.locator(".wf-mode-switch button").allTextContents();
  check(
    modes.some((t) => t.includes("Edycja")) && modes.some((t) => t.includes("Praca")),
    "Watch/Force shows Edycja and Praca modes",
  );
  check(
    !/Monitor Mode|Force Mode/.test(await watch.innerText()),
    "Watch/Force has no Monitor/Force Mode controls",
  );
  check((await page.locator(".wf-toolbar").count()) === 0, "Praca hides editing controls");
  await page.locator(".wf-mode-switch button", { hasText: "Edycja" }).click();
  await page.locator(".wf-toolbar").waitFor();
  const colButtons = await page.locator(".wf-col-btn").allTextContents();
  check(
    colButtons.map((s) => s.trim()).join(",") === "1,2,3,4,5,6,7,8,9,10",
    "Watch table offers column counts 1–10",
  );
  await page.locator(".wf-col-btn", { hasText: /^10$/ }).click();
  await page.waitForFunction(() => {
    const el = document.querySelector(".wf-grid");
    return el && getComputedStyle(el).gridTemplateColumns.split(" ").length === 10;
  });
  check(true, "selecting 10 columns updates the table grid to 10 columns");
  await page.locator(".wf-col-btn", { hasText: /^1$/ }).click();
  await page.waitForFunction(() => {
    const el = document.querySelector(".wf-grid");
    return el && getComputedStyle(el).gridTemplateColumns.split(" ").length === 1;
  });
  check(true, "selecting 1 column updates the table grid to 1 column");
  await page.locator(".wf-col-btn", { hasText: /^2$/ }).click();
  await page.locator(".wf-mode-switch button", { hasText: "Praca" }).click();
  await page.waitForFunction(() => !document.querySelector(".wf-toolbar"));
  check(true, "Praca hides editing controls again");

  // Section menu (⋯) with Pokaż/Ukryj on each section.
  await page.locator(".wf-sec-more .wf-more-btn").first().click();
  const sectionMenu = page.getByRole("menu", { name: /^Opcje sekcji/ });
  await sectionMenu.waitFor();
  check((await sectionMenu.innerText()).includes("Ukryj"), "section ⋯ menu exposes Pokaż/Ukryj");
  await sectionMenu.getByRole("menuitem", { name: "Ukryj", exact: true }).click();
  const collapsed = await page.locator(".wf-sec-head.sec-hidden").count();
  check(collapsed >= 1, "section menu Ukryj collapses the section");
  await page.locator(".wf-sec-more .wf-more-btn").first().click();
  await page.getByRole("menu", { name: /^Opcje sekcji/ }).getByRole("menuitem", { name: "Pokaż", exact: true }).click();
  check((await page.locator(".wf-sec-head.sec-hidden").count()) === 0, "section menu Pokaż expands it");

  // Hide/restore and undock/dock.
  await page.locator('button[title="Hide Watch / Force panel"]').click();
  await page.waitForFunction(() => !document.querySelector(".watch-dock"));
  await page.locator("[data-command=watch]").click();
  await page.locator(".watch-dock").waitFor();
  check(true, "Watch/Force panel can be hidden and restored from the toolbar");
  await page.locator('button[title="Undock Watch / Force (floating)"]').click();
  await page.locator(".watch-floating").waitFor();
  await page.locator('button[title="Dock Watch / Force on the right"]').click();
  await page.locator(".watch-dock").waitFor();
  check(true, "Watch/Force panel can be undocked and docked again");

  // ── Ladder editor: select, drag, clipboard, inline edit, errors ──────────
  await page.locator(".fav-item", { hasText: "Demo Start Stop" }).click();
  await page.locator(".nav-project-heading strong", { hasText: "Demo Start Stop" }).waitFor();
  await page.locator(".nothing").waitFor();
  check(true, "a project opens with no program open");
  await navProgram("Demo_Start_Stop").click();
  const cell = (id) => page.locator(`.editor-canvas [data-element-id="${id}"]`);
  const cellsOf = (n) =>
    page.locator("[data-rung-id]").nth(n).locator("[data-element-id]").evaluateAll((all) => all.map((c) => c.dataset.elementId));
  const settled = async (n, test, what) => {
    const end = Date.now() + 3000;
    while (Date.now() < end) {
      const ids = await cellsOf(n);
      if (test(ids)) return ids;
      await sleep(50);
    }
    throw new Error(`E2E assertion failed: ${what}; network has ${(await cellsOf(n)).join(" ")}`);
  };
  await cell("c_i1_stop").waitFor();
  const original = await cellsOf(0);
  const crooked = await page.evaluate(() => {
    const out = [];
    const box = (e) => e.getBoundingClientRect();
    for (const net of document.querySelectorAll("[data-rung-id]")) {
      const end = box([...net.querySelectorAll(".rail")].at(-1)).left;
      if ([...net.querySelectorAll(".gap, .cell")].some((e) => box(e).right > end + 1)) out.push("wire past the rail");
    }
    for (const block of document.querySelectorAll(".editor-canvas .fb")) {
      const edges = [...block.querySelectorAll(".val")].map((v) => `${Math.round(box(v).left)}-${Math.round(box(v).right)}`);
      if (new Set(edges).size !== 1) out.push(`uneven value boxes: ${block.innerText}`);
    }
    return out;
  });
  check(crooked.length === 0, `wires end at the rail and value boxes line up ${crooked.join("; ")}`);
  await cell("c_i1_stop").click();
  check((await page.locator('[aria-modal="true"]').count()) === 0, "a click selects an element and opens no dialog");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog", { name: /Styk rozwierny/ }).waitFor();
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !document.querySelector('[aria-modal="true"]'));
  check(true, "Enter opens the element properties and Escape closes them");

  const from = await cell("c_i1_stop").boundingBox();
  const to = await cell("c_q0_ton").boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 + 20, from.y + from.height / 2 + 20, { steps: 4 });
  await page.mouse.move(to.x + 4, to.y + to.height / 2, { steps: 12 });
  await page.mouse.up();
  await settled(1, (ids) => ids.includes("c_i1_stop"), "drag moves a contact to another network");
  check(!(await cellsOf(0)).includes("c_i1_stop"), "drag moves a contact to another network");
  await page.keyboard.press("ControlOrMeta+z");
  await settled(0, (ids) => ids.join() === original.join(), "Undo restores a drag");
  check(true, "Undo restores a drag");

  await cell("ton_0").click();
  await page.keyboard.press("ControlOrMeta+c");
  await page.keyboard.press("ControlOrMeta+v");
  await settled(1, (ids) => ids.length === 3, "copy and paste adds a timer");
  check(
    (await page.locator("[data-rung-id]").nth(1).innerText()).includes("T1"),
    "a pasted timer gets a free number",
  );
  await page.keyboard.press("Delete");
  await settled(1, (ids) => ids.length === 2, "Delete removes the selection");
  check(true, "Delete removes the selection");

  await cell("c_i0").click();
  await page.keyboard.press("F2");
  await page.keyboard.type("I9");
  await page.keyboard.press("Enter");
  await cell("c_i0").filter({ hasText: "I9" }).waitFor();
  check(true, "F2 edits the address on the diagram");

  await page.keyboard.press("n");
  await settled(1, (ids) => ids.length === 2 && !ids.includes("ton_0"), "N adds a network below");
  await page.keyboard.press("Escape");
  for (const id of await cellsOf(1)) {
    await cell(id).click();
    await page.keyboard.press("Delete");
  }
  await page.locator(".editor-toolbar button", { hasText: "Błędy: 1" }).waitFor();
  check(true, "an empty network is reported while editing");
  await page.locator("[data-rung-id]").nth(1).locator('[title="Polecenia dla sieci"]').click();
  await page.getByRole("menuitem", { name: /^Usuń/ }).click();
  await page.waitForFunction(() => !document.querySelector(".editor-toolbar .issues"));
  check((await cellsOf(1)).includes("ton_0"), "the network menu deletes a network");

  // ── Fields let in only what can become a good value ──────────────────────
  /** Clears a field, types `keys` one by one and gives what stays in it. */
  const typeInto = async (field, keys) => {
    await field.click();
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.press("Backspace");
    await page.keyboard.type(keys);
    return field.inputValue();
  };
  /** A paste event as the browser sends it; the clipboard of the computer is not touched. */
  const pasteInto = (field, text) =>
    field.evaluate((node, data) => {
      node.focus();
      node.select();
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", data);
      const event = new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true });
      return { refused: !node.dispatchEvent(event), value: node.value };
    }, text);
  const typing = async (field, keys, expected, what) => {
    const got = await typeInto(field, keys);
    check(got === expected, `${what}: "${keys}" leaves "${expected}" (got "${got}")`);
  };

  await cell("ton_0").dblclick({ position: { x: 5, y: 5 } });
  const timer = page.getByRole("dialog", { name: /TON/ });
  await timer.waitFor();
  const preset = timer.getByLabel("Czas PT", { exact: true });
  await typing(preset, "abc-1x.5s", "1.5s", "time PT");
  check((await timer.innerText()).includes("1.5 s = 1500 ms"), "the dialog reads the typed time");
  await preset.press("End");
  await page.keyboard.type("q");
  check((await timer.innerText()).includes("Podaj czas"), "a refused key says what the field takes");
  await preset.blur();
  check(!(await timer.innerText()).includes("Podaj czas"), "the reason goes away with the focus, as the value is good");
  await typing(timer.getByLabel("Numer timera"), "Tx9999", "T9", "timer number");
  await typing(timer.getByLabel("Wyjście Q"), "I0.zz9999", "I99", "address");
  const pasted = await pasteInto(preset, "tekst");
  check(pasted.refused && pasted.value === "1.5s", "a pasted word does not get into the time");
  check((await pasteInto(preset, " 250\t")).value === "250", "a pasted cell with spaces is trimmed");
  // A change that comes past the keyboard (drop, autofill) is taken back.
  await preset.evaluate((node) => {
    node.value = "zzz";
    node.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertFromDrop" }));
  });
  check((await preset.inputValue()) === "250", "a dropped word is taken back");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !document.querySelector('[aria-modal="true"]'));

  await cell("c_i0").click();
  await page.keyboard.press("F2");
  await page.keyboard.type("!?I9999");
  const inline = page.locator(".inline-value input");
  check((await inline.inputValue()) === "I99", "the diagram takes only addresses that exist");
  await page.keyboard.press("Escape");

  const version = page.getByLabel("Wersja programu");
  const versionBefore = await version.inputValue();
  await typing(version, "v2.x1", "2.1", "program version");
  await typeInto(version, "");
  await version.blur();
  check((await version.inputValue()) === versionBefore, "an empty version goes back");

  const cycle = page.getByLabel("Cycle time in milliseconds");
  const cycleBefore = await cycle.inputValue();
  await typing(cycle, "e-1000", "100", "cycle time");
  await typeInto(cycle, "2");
  await cycle.blur();
  check((await cycle.inputValue()) === cycleBefore, "an unfinished cycle time goes back");
  await cycle.press("ArrowUp");
  check((await cycle.inputValue()) === String(Number(cycleBefore) + 5), "arrows change a number by its step");
  await typeInto(cycle, cycleBefore);
  await cycle.press("Enter");

  // ── Fast programming: names, copies, ready networks, Watch, why, chart ───
  const nets = page.locator("[data-rung-id]");
  const netCount = () => nets.count();
  const netText = async (i) => (await nets.nth(i).innerText()).replace(/\s+/g, " ");
  const dialog = (name) => page.getByRole("dialog", { name });
  const noDialog = () => page.waitForFunction(() => !document.querySelector('[aria-modal="true"]'));

  await cell("c_i0").click();
  await page.keyboard.press("n");
  await page.locator(".inline-value input").waitFor();
  await page.keyboard.type("I7 Krancowka");
  await page.keyboard.press("Tab");
  await page.keyboard.type("Q7");
  await page.keyboard.press("Enter");
  await nets.nth(1).filter({ hasText: "Q7" }).filter({ hasText: "Krancowk" }).waitFor();
  check(true, "a network is typed with Tab, and its input gets a new tag");

  const typed = await cellsOf(1);
  await cell(typed.at(-1)).click();
  await page.keyboard.press("?");
  const why = page.getByRole("region", { name: "Dlaczego nie działa?" });
  await why.waitFor();
  const reasons = (await why.innerText()).replace(/\s+/g, " ");
  check(reasons.includes("PLC stoi") && reasons.includes("I7 = 0, a ten styk przewodzi przy 1"), `"?" names what blocks a coil (${reasons})`);
  check((await page.locator(".cell.blocks").count()) === 1, "the blocking contact is marked on the diagram");
  await page.keyboard.press("a");
  const added = page.locator(".toast-message", { hasText: "Dodano do Watch: Q7" });
  await added.waitFor();
  check(true, "A adds the selected signal to Watch");
  const [note, panel] = [await added.boundingBox(), await why.boundingBox()];
  check(note.y + note.height <= panel.y, "a message does not cover the answer");
  await page.keyboard.press("Escape");
  await why.waitFor({ state: "detached" });
  check(true, "Escape closes the answer");

  const before = await netCount();
  await page.keyboard.press("ControlOrMeta+Shift+d");
  await dialog("Kopie z kolejnymi adresami").waitFor();
  await page.keyboard.press("Enter");
  await noDialog();
  await nets.nth(2).filter({ hasText: "Q8" }).scrollIntoViewIfNeeded({ timeout: 5000 });
  check((await netCount()) === before + 1 && /I8.*Q8/.test(await netText(2)), `a copy goes to the next addresses (${await netText(2)})`);

  await page.keyboard.press("ControlOrMeta+Shift+f");
  const replace = dialog("Zamień adres");
  await replace.waitFor();
  await replace.getByLabel("Zamień", { exact: true }).fill("Q8");
  await replace.getByLabel("Na", { exact: true }).fill("Q12");
  await replace.getByRole("button", { name: "Zamień (1)" }).click();
  await noDialog();
  check((await netText(2)).includes("Q12"), "an address is replaced after its places were shown");

  await page.keyboard.press("g");
  await dialog("Gotowe sieci").waitFor();
  await dialog("Gotowe sieci").getByRole("button", { name: "Wstaw", exact: true }).click();
  await noDialog();
  check((await netCount()) > before + 1, "a ready network is inserted");

  await page.locator(".wf-mode-bar").getByRole("button", { name: "Wykres" }).click();
  const chart = page.getByRole("region", { name: "Wykres sygnałów w czasie" });
  await chart.waitFor();
  check((await chart.locator(".name").count()) > 0 && (await chart.innerText()).includes("Naciśnij Start PLC"), "the chart opens with the signals of the table");
  await page.locator(".wf-mode-bar").getByRole("button", { name: "Wykres" }).click();

  // ── Themes Light / Dark / System ─────────────────────────────────────────
  async function setTheme(label) {
    await page.locator(".app-menu-btn", { hasText: /^View$/ }).click();
    await page.getByRole("menuitemradio", { name: new RegExp(label) }).click();
    const expected = label.split(" ")[0].toLowerCase();
    await page.waitForFunction((t) => document.documentElement.dataset.theme === t, expected);
    await page.waitForFunction((t) => {
      try {
        return JSON.parse(localStorage.getItem("plc-sim-workspace") ?? "{}").theme === t;
      } catch {
        return false;
      }
    }, expected);
  }
  const bg = () => page.evaluate(() => getComputedStyle(document.getElementById("app")).backgroundColor);
  const lightBg = await bg();
  await setTheme("Dark Theme");
  const darkBg = await bg();
  check(lightBg !== darkBg, "Dark theme changes rendered background tokens");
  await setTheme("Light Theme");
  check((await bg()) === lightBg, "Light theme restores light background tokens");

  // ── Every text of every page of the project can be read ──────────────────
  for (const theme of ["Dark Theme", "Light Theme"]) {
    await setTheme(theme);
    const bad = await hardToReadInProject(page);
    check(!bad.length, `${theme}: every text has enough contrast and size ${bad.slice(0, 5).join(" | ")}`.trim());
  }

  await setTheme("System Theme");
  const savedTheme = await page.evaluate(
    () => JSON.parse(localStorage.getItem("plc-sim-workspace") ?? "{}").theme,
  );
  check(savedTheme === "system", "selected theme is persisted in the workspace");

  // ── Menu bar and small windows ───────────────────────────────────────────
  const menuButton = (label) => page.locator(".app-menu-btn", { hasText: new RegExp(`^${label}$`) });
  const drop = page.locator(".app-menu-drop");
  for (const width of [1440, 1024]) {
    await page.setViewportSize({ width, height: 700 });
    for (const label of ["File", "Edit", "View", "Project", "Tools", "Communication", "Help"]) {
      await menuButton(label).click();
      const [button, menu] = [await menuButton(label).boundingBox(), await drop.boundingBox()];
      // At the right edge it moves in as far as it has to.
      const x = Math.min(button.x, width - menu.width - 6);
      check(Math.abs(menu.x - x) <= 1 && menu.x + menu.width >= button.x + button.width, `${label} opens under its button at ${width} px`);
      check(menu.y >= button.y + button.height && menu.y + menu.height <= 700, `${label} fits into the window at ${width} px`);
      await page.keyboard.press("Escape");
      await drop.waitFor({ state: "detached" });
    }
    const overlap = await page.evaluate(() => {
      const boxes = [...document.querySelectorAll(".statusbar .status-item")].filter((e) => e.offsetWidth).map((e) => e.getBoundingClientRect());
      const bar = document.querySelector(".app-menubar");
      return boxes.some((b, i) => i && b.left < boxes[i - 1].right - 1) || boxes.at(-1).right > innerWidth || bar.scrollWidth > bar.clientWidth;
    });
    check(!overlap, `status bar and menu bar fit at ${width} px`);
  }
  await menuButton("File").click();
  await menuButton("Tools").hover();
  check((await drop.getAttribute("aria-label")) === "Tools", "pointing at another menu opens it");
  await page.keyboard.press("ArrowRight");
  check((await drop.getAttribute("aria-label")) === "Communication", "the right arrow goes to the next menu");
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const part of [checkShortcuts, checkFormats, checkGithub, checkStep7, checkAccess]) await part(page, check);

  // ── Result ───────────────────────────────────────────────────────────────
  if (pageErrors.length) throw new Error(`page errors: ${pageErrors.join(" | ")}`);
  const relevantConsoleErrors = consoleErrors.filter((e) => !e.includes("favicon"));
  if (relevantConsoleErrors.length) {
    throw new Error(`console errors: ${relevantConsoleErrors.slice(0, 3).join(" | ")}`);
  }
  console.log(
    JSON.stringify(
      {
        status: "PASS",
        checks: steps.length,
        startup,
        projectSwitchMs: switchMeasured,
        themes: { lightBg, darkBg },
      },
      null,
      2,
    ),
  );
} catch (e) {
  failure = e;
  console.error("E2E FAILED:", e instanceof Error ? e.message : e);
  console.error("passed checks so far:", steps.length, steps.slice(-3));
  if (pageErrors.length) console.error("page errors:", pageErrors);
  if (consoleErrors.length) console.error("console errors:", consoleErrors.slice(0, 5));
  if (serverLog.trim()) console.error("preview log tail:", serverLog.trim().split("\n").slice(-8).join("\n"));
} finally {
  await browser?.close().catch(() => {});
  server.kill("SIGTERM");
  await sleep(150);
  if (failure) process.exit(1);
}
