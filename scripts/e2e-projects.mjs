// The history of projects in the File menu. Part of scripts/e2e.mjs; the other parts open their project with it.
export async function openProject(page, name) {
  await page.locator(".app-menu-btn").first().click();
  await page.getByRole("menuitem", { name: /Wszystkie projekty|All projects/ }).click();
  await page.locator("[role=dialog] .project", { hasText: name }).click();
}

export async function checkHistory(page, check) {
  await page.locator(".app-menu-btn").first().click();
  const items = await page.locator("[role=menu] [role=menuitem]").allInnerTexts();
  const demo = items.findIndex((i) => i.includes("Demo Start Stop"));
  const tank = items.findIndex((i) => i.includes("Water_Tank_Dual_Pump"));
  check(demo >= 0 && tank > demo, "File has the history, the project opened last on top");
  check(!items.some((i) => i.includes("Transport 5 Stations")), "the open project is not offered to be opened");
  await page.keyboard.press("Escape");
  check((await page.locator(".nav-panel .project, .nav-panel .fav-item").count()) === 0, "the navigator shows only the open project");
}
