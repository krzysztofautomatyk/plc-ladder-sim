// The format of values, and the editors of S7 blocks in the bundled example. Part of scripts/e2e.mjs.

import { checkSpoken } from "./e2e-access.mjs";

/** A register of a Watch table in hexadecimal; the choice is saved with the project. */
export async function checkFormats(page, check) {
  if (!(await page.locator(".watch-dock").count())) await page.locator("[data-command=watch]").click();
  const value = page.locator(".wf-cell .wf-num").first();
  const before = await value.innerText();
  await value.click();
  await page.locator("[role=menu] button", { hasText: "Szesnastkowo" }).click();
  await page.waitForFunction(() => document.querySelector(".wf-cell .wf-num").textContent.startsWith("16#"));
  check(!before.includes("#"), `a value is shown in hexadecimal (${before} → ${await value.innerText()})`);
  await page.locator("[data-command=save]").click();
  await page.waitForFunction(() => (localStorage.getItem("plc-sim-workspace") ?? "").includes('"format":"hex"'));
  check(true, "the format is saved with the project");
}

export async function checkStep7(page, check) {
  page.setDefaultTimeout(8000);
  await page.locator(".app-menubar button", { hasText: "Help" }).click();
  await page.getByRole("menuitem", { name: /S7/ }).first().click();
  const tree = page.locator(".tree");
  const leaf = (name) => tree.locator(".leaf:not([draggable])", { has: page.locator(".nav-label", { hasText: new RegExp(`^${name}$`) }) });
  await leaf("Main").waitFor();
  check((await page.locator(".net").count()) === 0, "the S7 example opens no block by itself");
  if (await page.locator(".watch-dock").count()) await page.locator("[data-command=watch]").click();

  await leaf("Main").click();
  const nets = page.locator("section.net");
  await nets.first().waitFor();
  const before = await nets.count();
  const add = (language) => page.locator(".sheets .add button, .sheets button", { hasText: new RegExp(`^${language}$`) }).last().click();
  const count = async (n, what) => {
    await page.waitForFunction((n) => document.querySelectorAll("section.net").length === n, n);
    check(true, what);
  };
  const last = nets.last();

  // Instructions and Watch share the panel at the right side.
  const dock = page.locator(".watch-dock");
  await dock.locator("[data-instruction]").first().waitFor();
  check((await dock.getAttribute("data-tab")) === "instructions" && (await page.locator("[data-instruction]").count()) > 20, "the instructions of a block stand in the panel at the right side");
  const rows = await dock.locator("[data-instruction]:visible").evaluateAll((all) => all.map((e) => e.getBoundingClientRect().height));
  check(Math.max(...rows) <= 30, "every instruction takes one line");
  await page.locator("[data-command=watch]").click();
  await dock.getByRole("tab", { name: "Instrukcje" }).waitFor();
  check((await dock.getAttribute("data-tab")) === "watch" && (await dock.locator(".s7-watch").count()) === 1, "the eye brings Watch in front of the instructions");
  await dock.getByRole("tab", { name: "Instrukcje" }).click();
  check((await dock.locator("[data-instruction]").count()) > 20, "and a tab goes back");
  const bars = await page.locator(".top, .page > .bar").evaluateAll((all) => all.map((e) => Math.round(e.getBoundingClientRect().height)));
  check(bars.length === 2 && bars.every((h) => h <= 50), `two bars of one line stand above a block (${bars.join(" + ")} px)`);
  await page.locator("[data-command=watch]").click();
  await page.locator("[data-command=watch]").click();
  await checkSpoken(page, check);

  // Search stands in the menu Edit of a block of S7 as well.
  const fromEdit = async (words) => {
    await page.locator(".app-menu-btn").nth(1).click();
    await page.locator("[role=menu] button", { hasText: words }).click();
  };
  await fromEdit("Szukaj w sieciach");
  await page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "Szukaj w sieciach bloku");
  check(true, "Edit → search in the networks goes to the field of the open block");
  await fromEdit("Szukaj w całym projekcie");
  await page.getByRole("dialog").locator("input[type=search]").waitFor();
  check(true, "Edit → search in the whole project opens the search");
  await page.keyboard.press("Escape");
  await page.getByRole("dialog").waitFor({ state: "detached" });

  // LAD: a contact typed on the keyboard, a block dragged from the project tree.
  await page.getByRole("button", { name: "Dodaj nowy network", exact: true }).click();
  await count(before + 1, "the button under the last network adds one more");
  await page.locator(".favorites button").first().click();
  await page.locator(".field input").waitFor();
  await page.keyboard.type("Reset");
  await page.keyboard.press("Enter");
  await last.locator("svg", { hasText: '"Reset"' }).waitFor();
  check(true, "a contact gets its operand on the keyboard");
  await page.keyboard.press("Escape");
  if (!(await leaf("Conveyor").count())) await tree.locator(".nav-item", { hasText: "Linia" }).first().click();
  const [from, to] = [await leaf("Conveyor").boundingBox(), await last.locator("svg").last().boundingBox()];
  await page.mouse.move(from.x + 60, from.y + 10);
  await page.mouse.down();
  await page.mouse.move(from.x + 90, from.y + 30, { steps: 3 });
  await page.mouse.move(to.x + 200, to.y + 40, { steps: 8 });
  await page.mouse.up();
  await last.locator("svg", { hasText: "Conveyor" }).waitFor();
  check((await leaf("Conveyor_DB_1").count()) + (await last.locator("svg", { hasText: "Conveyor_DB_1" }).count()) > 0, "a block dragged from the tree is called with a data block of its own");
  await page.keyboard.press("Escape");

  // STL: the text stays readable under the pointer.
  await add("STL");
  await count(before + 2, "a network in STL is added under a network in LAD");
  await page.keyboard.type('A "Reset"\n= "Lamp_Done"\n');
  const text = last.locator("textarea").last();
  await text.hover();
  check((await text.evaluate((e) => getComputedStyle(e).backgroundColor)) === "rgba(0, 0, 0, 0)", "the pointer does not hide the code");

  await last.getByRole("button", { name: "Usuń network" }).click();
  await count(before + 1, "a network is deleted");
  await page.keyboard.press("ControlOrMeta+z");
  await count(before + 2, "Undo brings a deleted network back");

  await page.getByRole("button", { name: "Zastosuj" }).click();
  await page.locator(".toast-message", { hasText: "Blok Main zapisany" }).waitFor();
  check((await leaf("Main").locator(".dirty").count()) === 0, "a saved block has no unsaved changes");
  await page.keyboard.press("ControlOrMeta+z");

  // GRAPH: a step more, and the chart shows it.
  await leaf("Nowy blok…").click();
  const dialog = page.getByRole("dialog", { name: "Nowy blok" });
  await dialog.locator("input").first().fill("Kroki");
  await dialog.locator("select").nth(1).selectOption("GRAPH");
  await dialog.getByRole("button", { name: "Utwórz" }).click();
  const chart = page.locator("svg", { hasText: "Step1" }).first();
  await chart.waitFor();
  await page.getByRole("button", { name: /^Krok i przejście/ }).click();
  await page.locator("svg", { hasText: "S2" }).first().waitFor();
  check(true, "a step and a transition are put into the chart of GRAPH");
  await page.locator("svg text", { hasText: /^S2$/ }).first().click();
  await page.keyboard.press("Delete");
  await page.waitForFunction(() => ![...document.querySelectorAll("svg text")].some((e) => e.textContent === "S2"));
  check(true, "a chosen step is deleted with its transition");
  await page.getByRole("button", { name: "Zastosuj" }).click();
  await page.locator(".toast-message", { hasText: "Blok Kroki zapisany" }).waitFor();

  // A draft outlives its page: the undone change of Main is still open and can still be saved.
  const tab = page.locator("[role=tab], .tab", { hasText: "Main [OB1]" }).first();
  check((await tab.locator(".tab-dot").count()) === 1, "a draft stays when another block is opened");
  await leaf("Main").click();
  await nets.first().waitFor();
  await page.getByRole("button", { name: "Zastosuj" }).click();
  await tab.locator(".tab-dot").waitFor({ state: "detached" });
  check(true, "a draft that was left and opened again is saved");

  // Back to TIA Portal: only the chosen block, with a plan and consent.
  await leaf("Main").click();
  await nets.first().waitFor();
  await page.getByRole("button", { name: "Więcej", exact: true }).first().click();
  await page.locator("[role=menu] button", { hasText: "Wyślij do TIA" }).click();
  await page.locator(".session button", { hasText: "Wybierz" }).click();
  await page.getByRole("button", { name: "Pokaż plan zmian" }).click();
  const send = page.getByRole("button", { name: "Przenieś do TIA Portal" });
  await send.waitFor();
  check(await send.isDisabled(), "no block of TIA Portal is replaced without consent");
  if (process.env.E2E_SHOTS) await page.screenshot({ path: `${process.env.E2E_SHOTS}/plan.png` });
  await page.locator(".check", { hasText: "Zgadzam się zastąpić" }).locator("input").check();
  await send.click();
  await page.locator(".result", { hasText: "Program jest w TIA Portal" }).waitFor();
  if (process.env.E2E_SHOTS) await page.screenshot({ path: `${process.env.E2E_SHOTS}/result.png` });
  check(true, "a changed block goes back to the project of TIA Portal");
  await page.locator(".result button", { hasText: "Zakończ" }).click();
  await page.locator(".way", { hasText: "Wyślij zmienione bloki" }).click();
  await page.locator(".tia-table", { hasText: "Kroki" }).waitFor();
  check((await page.locator(".tia-table td", { hasText: /^Main$/ }).count()) === 0, "a block that was sent is no longer changed");
}
