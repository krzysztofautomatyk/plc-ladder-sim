// Keys of the window: tabs, tooltips of the quick icons, shortcuts and their change in the settings. Part of scripts/e2e.mjs.

/** The PLC of the browser stand-in does not start, so the message tells that the command has run. */
const FAILED = /Program not loaded|Cyclic call|Simulation not started/;

export async function checkShortcuts(page, check) {
  await checkTabs(page, check);
  const mac = await page.evaluate(() => /Mac/.test(navigator.platform));
  const [start, shown] = mac ? ["Meta+r", "⌘R"] : ["F5", "F5"];
  const tip = page.getByRole("tooltip");
  const toast = page.locator(".toast-message", { hasText: FAILED });
  const dismiss = async () => {
    if (await toast.count()) await toast.getByRole("button").click();
  };

  check((await page.locator(".app-brand").count()) === 0, "the name of the application is not in the menu bar");
  await page.locator("[data-command=start]").hover();
  await tip.waitFor();
  check((await tip.innerText()).includes("Start PLC") && (await tip.locator("kbd").innerText()) === shown, `the tooltip of Start names ${shown}`);
  // The button of Stop is disabled now and still says what it is.
  const stop = await page.locator("[data-command=stop]").boundingBox();
  await page.mouse.move(stop.x + stop.width / 2, stop.y + stop.height / 2);
  await tip.filter({ hasText: "Stop PLC" }).waitFor();
  check(true, "a disabled icon has a tooltip as well");
  await page.mouse.move(700, 500);
  await tip.waitFor({ state: "detached" });

  const watch = page.locator(".watch-dock");
  const before = await watch.count();
  await page.keyboard.press("ControlOrMeta+Shift+w");
  await page.waitForFunction((n) => document.querySelectorAll(".watch-dock").length !== n, before);
  await page.keyboard.press("ControlOrMeta+Shift+w");
  await page.waitForFunction((n) => document.querySelectorAll(".watch-dock").length === n, before);
  check(true, "the shortcut shows and hides the Watch panel");

  // The settings of the application hold for every project and outlive a new start.
  await page.keyboard.press("ControlOrMeta+,");
  const settings = page.getByRole("dialog", { name: "Ustawienia aplikacji" });
  await settings.waitFor();
  check((await settings.getByText("Kopia robocza").count()) > 0 && (await settings.locator("select").count()) >= 3, "the settings have language, theme, autosave and the recovery copy");
  await settings.getByRole("button", { name: "Skróty klawiszowe…" }).click();
  const dialog = page.getByRole("dialog");
  const row = (id) => dialog.locator(`[data-shortcut=${id}] .keys`);
  await row("start").waitFor();
  await row("start").click();
  await page.keyboard.press("k");
  check((await dialog.getByRole("status").innerText()).includes("wpisuje tekst"), "a plain letter is refused as a shortcut");
  await page.keyboard.press("ControlOrMeta+s");
  check((await dialog.getByRole("status").innerText()).includes("Save Project"), "keys of another command are refused and it is named");
  await page.keyboard.press("F9");
  check((await row("start").innerText()) === "F9", "new keys are taken over");
  const other = mac ? "Windows" : "macOS";
  await dialog.getByRole("tab", { name: other }).click();
  check((await row("start").innerText()) === (mac ? "F5" : "⌘R"), "another system keeps its own shortcuts");
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "detached" });

  await dismiss();
  await page.keyboard.press(start);
  await page.waitForTimeout(300);
  check((await toast.count()) === 0, "the old keys no longer start the PLC");
  await page.keyboard.press("F9");
  await toast.waitFor();
  check(true, "the new keys start the PLC");
  await dismiss();
  await toast.waitFor({ state: "detached" });
  await page.keyboard.press("F9");
  await toast.waitFor();
  check(true, "the same error is shown again after its message was closed");
  const kept = await page.evaluate(() => localStorage.getItem("plc-sim-shortcuts"));
  check(kept.includes("\"start\":\"F9\""), "the choice is kept on this computer");
  await page.evaluate(() => localStorage.removeItem("plc-sim-shortcuts"));
}

/** A row of tabs is one stop, and the arrows walk in it. */
async function checkTabs(page, check) {
  await page.locator(".app-menu-btn", { hasText: /^Help$/ }).click();
  await page.getByRole("menuitem", { name: /^About/ }).click();
  const tabs = page.getByRole("dialog").getByRole("tab");
  await tabs.first().focus();
  await page.keyboard.press("ArrowRight");
  check((await tabs.nth(1).getAttribute("aria-selected")) === "true", "the right arrow opens the next tab");
  check((await tabs.nth(0).getAttribute("tabindex")) === "-1", "only the open tab is a stop of the Tab key");
  await page.keyboard.press("Escape");
}
