// Every menu, view and dialog in Polish and in English: nothing in the other language, no broken placeholder and
// nothing cut off at 1024×700. Part of scripts/e2e.mjs.
import { openProject } from "./e2e-projects.mjs";

const POLISH = /[ąćęłńóśźżĄĆĘŁŃÓŚŹŻ]/;
/** Names of data and of languages stay as they are. */
const NAMES = /^(Polski|English)$/;
/** Menu items that leave the page or ask the system. */
const LEAVE = /Quit|Zakończ|Close Project|Zamknij projekt|Delete|Usuń|diagnost|Full Screen|Pełny ekran/i;

/** Texts on the screen, with those that only a screen reader or a tooltip has. */
const texts = (page) =>
  page.evaluate(() => {
    const out = new Set();
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const { parentElement: at, textContent } = walk.currentNode;
      const text = textContent.trim();
      // What the user has written, and code, have no language of the window.
      if (text && at.checkVisibility() && !at.closest("[data-element-id], code, pre, .net, .wf-desc, .wf-tag, .nav-project-heading, .toast-message")) out.add(text);
    }
    for (const at of document.querySelectorAll("[aria-label], [title], [placeholder]")) {
      if (!at.checkVisibility() || at.closest("[data-element-id], .net, .wf-cell")) continue;
      for (const name of ["aria-label", "title", "placeholder"]) if (at.getAttribute(name)) out.add(at.getAttribute(name).trim());
    }
    return [...out];
  });

async function tour(page, language) {
  await page.evaluate((language) => {
    localStorage.clear();
    localStorage.setItem("plc-sim-language", language);
  }, language);
  await page.reload({ waitUntil: "load" });
  await openProject(page, "Demo Start Stop");
  await page.locator(".nav-item", { hasText: "Demo_Start_Stop" }).first().click();
  await page.locator(".ins-bar").waitFor();

  const seen = new Map();
  const look = async (where) => {
    for (const text of await texts(page)) if (!seen.has(text)) seen.set(text, where);
    const wide = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth || document.querySelector(".app-shell").scrollWidth > innerWidth);
    if (wide) throw new Error(`${language}, ${where}: the window scrolls sideways`);
  };
  await look("ladder");
  const menus = page.locator(".app-menu-root button");
  for (let m = 0; m < (await menus.count()); m++) {
    const name = (await menus.nth(m).innerText()).trim();
    await menus.nth(m).click();
    const items = page.locator(".app-menu-drop button");
    await items.first().waitFor();
    await look(`menu ${name}`);
    const all = await items.evaluateAll((list) => list.map((b) => ({ text: b.innerText.trim(), off: b.disabled, role: b.getAttribute("role") })));
    await page.keyboard.press("Escape");
    // The first two menus open files and change the program.
    if (m < 4) continue;
    for (const [i, item] of all.entries()) {
      if (item.off || item.role !== "menuitem" || LEAVE.test(item.text)) continue;
      await menus.nth(m).click();
      await items.nth(i).click();
      await page.waitForTimeout(180);
      await look(`${name} → ${item.text.split("\n")[0]}`);
      for (let n = 0; n < 3 && (await page.locator('[aria-modal="true"]').count()); n++) {
        await page.keyboard.press("Escape");
        await page.waitForTimeout(60);
      }
    }
  }
  return seen;
}

export async function checkLanguages(page, check) {
  const size = page.viewportSize();
  await page.setViewportSize({ width: 1024, height: 700 });
  const [pl, en] = [await tour(page, "pl"), await tour(page, "en")];
  await page.setViewportSize(size);
  const holes = [...pl, ...en].filter(([text]) => /\{\d+\}|\bundefined\b|\[object |\bNaN\b/.test(text));
  check(holes.length === 0, `no text has a hole${holes.length ? `: ${JSON.stringify(holes.slice(0, 5))}` : ""}`);
  const polish = [...en].filter(([text]) => POLISH.test(text) && !NAMES.test(text));
  check(polish.length === 0, `the English window has no Polish text${polish.length ? `: ${JSON.stringify(polish.slice(0, 12))}` : ` (${en.size} texts)`}`);
  // A sentence that is the same in both was not translated.
  const same = [...pl].filter(([text]) => en.has(text) && /^[A-Z][a-z]+( [a-z]+){3,}/.test(text));
  check(same.length === 0, `the Polish window has no English sentence${same.length ? `: ${JSON.stringify(same.slice(0, 12))}` : ` (${pl.size} texts)`}`);
}
