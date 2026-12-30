// Keyboard, screen reader and small windows. Part of scripts/e2e.mjs.
import { openProject } from "./e2e-projects.mjs";

/** Stops of Tab inside a bar. */
const stops = (page, bar) => page.locator(bar).evaluate((el) => [...el.querySelectorAll("button")].filter((b) => b.tabIndex === 0 && !b.disabled).length);
const told = (page) => page.locator("[data-announcer]");

/** Begins anew with the demo program, and comes last: it changes the language. */
export async function checkAccess(page, check) {
  await page.evaluate(() => {
    localStorage.clear();
    localStorage.setItem("plc-sim-language", "source");
  });
  await page.reload({ waitUntil: "load" });
  await openProject(page, "Demo Start Stop");
  const discard = page.getByRole("alertdialog").getByRole("button").last();
  await page.locator(".nav-item", { hasText: "Demo_Start_Stop" }).or(discard).first().waitFor();
  if (await discard.count()) await discard.click();
  await page.locator(".nav-item", { hasText: "Demo_Start_Stop" }).first().click();
  await page.locator(".ins-bar").waitFor();
  check((await stops(page, ".quick")) === 1 && (await stops(page, ".app-menu-root")) === 1 && (await stops(page, ".ins-bar")) === 1, "every bar is one stop of Tab");
  const first = page.locator(".quick button").first();
  await first.focus();
  await page.keyboard.press("End");
  const last = await page.evaluate(() => document.activeElement.dataset.command);
  await page.getByRole("tooltip").waitFor();
  await page.keyboard.press("Escape");
  await page.getByRole("tooltip").waitFor({ state: "detached" });
  check(!!last && (await page.evaluate(() => document.activeElement.dataset.command)) === last, "End goes to the last icon, and Escape closes only its tooltip");

  const menus = page.locator(".app-menu-root button");
  await menus.first().focus();
  await page.keyboard.press((await menus.last().innerText()).trim()[0]);
  check(await menus.last().evaluate((el) => el === document.activeElement), "a letter goes to the menu that begins with it");

  const cells = page.locator('.editor-canvas [data-element-id][tabindex="0"]');
  check((await cells.count()) === 1, "the ladder is one stop of Tab");
  await cells.focus();
  await page.keyboard.press("ArrowRight");
  check((await cells.count()) === 1 && (await cells.evaluate((el) => el === document.activeElement)), "an arrow takes the stop with it");

  check((await page.locator('[role="tab"] button, button button').count()) === 0, "no control stands inside another one");
  const tab = page.locator('.editor-tab.active [role="tab"]');
  check((await page.locator(`#${await tab.getAttribute("aria-controls")}`).getAttribute("role")) === "tabpanel", "the open tab names its panel");

  // Another language keeps the window as it is: the same elements, the same focus.
  await tab.focus();
  await page.evaluate(() => (document.activeElement.dataset.kept = "1"));
  const menu = async (label) => {
    await page.locator(".app-menu-root button").nth(2).click();
    await page.getByRole("menuitemradio", { name: label, exact: true }).click();
  };
  await menu("English");
  await page.locator(".statusbar", { hasText: "PLC" }).waitFor();
  check((await page.evaluate(() => document.documentElement.lang)) === "en" && (await page.locator("[data-kept]").count()) === 1, "another language does not build the window anew");

  const size = page.viewportSize();
  for (const [width, height] of [[1024, 700], [683, 467]]) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(150);
    const out = await page.evaluate(() =>
      [".app-menu-root button:last-child", ".status-messages", ".statusbar .clock"].filter((s) => {
        const box = document.querySelector(s).getBoundingClientRect();
        return box.left < 0 || box.right > innerWidth + 1 || box.bottom > innerHeight + 1;
      }),
    );
    check(out.length === 0, `at ${width}×${height} the menu, the messages and the clock are in the window${out.length ? `: ${out}` : ""}`);
  }
  await page.setViewportSize(size);
}

/** With the editor of an S7 block open and a network of LAD in it. */
export async function checkSpoken(page, check) {
  const net = page.locator("[data-net]").first();
  await net.focus();
  await page.keyboard.press("Home");
  await page.waitForFunction(() => /1 z \d+/.test(document.querySelector("[data-announcer]").textContent));
  check(true, `an arrow in a network says where it is: ${(await told(page).innerText()).trim()}`);
}
