// The tools around S7 blocks: calls after a change of the interface, the picture of a change, tags, scenarios and
// the recorder. Runs in the example that checkStep7 has left open. Part of scripts/e2e.mjs.

export async function checkS7Tools(page, check) {
  const tree = page.locator(".tree");
  const leaf = (name) => tree.locator(".leaf", { has: page.locator(".nav-label", { hasText: new RegExp(`^${name}$`) }) });
  const row = (name) => tree.locator(".nav-item[aria-expanded]", { has: page.locator(".nav-label", { hasText: new RegExp(`^${name}$`) }) });
  const open = async (name) => {
    if ((await row(name).getAttribute("aria-expanded")) === "false") await row(name).click();
  };
  const shot = async (name) => process.env.E2E_SHOTS && (await page.screenshot({ path: `${process.env.E2E_SHOTS}/${name}.png` }));

  // A new input of Conveyor: the calls in Main have to follow.
  await open("Linia");
  await leaf("Conveyor").click();
  await page.locator("section.net").first().waitFor();
  const fold = page.locator(".fold", { hasText: "Interfejs bloku" });
  if ((await fold.getAttribute("aria-expanded")) === "false") await fold.click();
  const fresh = page.getByLabel("Nowa zmienna w Input");
  await fresh.fill("E2E_New");
  await fresh.press("Enter");
  const update = page.locator(".notes", { hasText: "Interfejs bloku się zmienił" }).getByRole("button");
  await update.waitFor();
  check(true, "a changed interface says that calls have to follow");
  await page.getByRole("button", { name: "Więcej", exact: true }).first().click();
  await page.locator("[role=menu] button", { hasText: "Pokaż zmiany" }).click();
  const review = page.getByRole("dialog", { name: /Zmiany w bloku/ });
  await review.getByText("Interfejs i dane").waitFor();
  await shot("review");
  check(true, "the changes of a block are shown before they are applied");
  await review.getByRole("button", { name: "Anuluj" }).click();
  await update.click();
  const ask = page.getByRole("alertdialog").or(page.getByRole("dialog")).filter({ hasText: "Zaktualizowano wywołania w: Main" });
  await ask.waitFor();
  await ask.getByRole("button", { name: "Zastosuj wszystkie (2)" }).click();
  await page.locator(".toast-message", { hasText: "Bloki zapisane razem" }).waitFor();
  check((await tree.locator(".dirty").count()) === 0, "the block and its caller are applied as one change");

  // A block that was changed goes back only after a question with the difference.
  await page.getByRole("button", { name: "Więcej", exact: true }).first().click();
  await page.locator("[role=menu] button", { hasText: "Cofnij do TIA" }).click();
  const back = page.getByRole("dialog", { name: /Cofnąć blok/ });
  await back.getByText("Interfejs i dane").waitFor();
  await back.getByRole("button", { name: "Anuluj" }).click();
  check(true, "going back to TIA Portal shows what would be lost and asks");

  // Tags.
  await open("PLC tags");
  await leaf("IO").click();
  await page.getByRole("button", { name: "Edytuj" }).click();
  const names = page.locator("td input[aria-label=Nazwa]");
  const before = await names.count();
  await page.getByRole("button", { name: "Dodaj tag" }).click();
  check((await names.count()) === before + 1, "a tag is added to a table");
  await names.last().fill(await names.first().inputValue());
  await names.last().press("Tab");
  await page.locator("td [role=alert]").first().waitFor();
  check(await page.getByRole("button", { name: "Zastosuj" }).isDisabled(), "a name that is taken cannot be applied");
  await names.last().fill("E2E_Tag");
  await names.last().press("Tab");
  await page.getByRole("button", { name: "Zastosuj" }).click();
  await page.locator(".toast-message", { hasText: "IO zapisany" }).waitFor();
  await shot("tags");
  await page.getByRole("button", { name: "Zakończ edycję" }).click();
  await page.locator("[data-tag=E2E_Tag]").waitFor();
  check(true, "the new tag stands in the table of the project");

  // Scenarios and the recorder; nothing runs in the browser, so only what is kept is checked.
  await open("Symulacja");
  await leaf("Scenariusze testów").click();
  await page.getByRole("button", { name: "Nowy scenariusz" }).click();
  const run = page.locator(".one").getByRole("button", { name: "Uruchom", exact: true });
  check(await run.isDisabled(), "a scenario that checks nothing cannot be run");
  await page.getByRole("button", { name: "Dodaj oczekiwaną wartość" }).click();
  await page.locator(".pair input").first().fill('"E2E_Tag"');
  await page.locator(".pair input").first().press("Tab");
  await page.waitForFunction(() => (localStorage.getItem("plc-sim-workspace") ?? "").includes("s7:trials"));
  check(await run.isEnabled(), "a scenario is kept with the project and can be run");
  await shot("trials");
  await leaf("Nagranie przebiegów").click();
  await page.getByRole("button", { name: "Dodaj zmienną", exact: true }).click();
  await page.getByText("Wyzwalacz", { exact: true }).waitFor();
  check(await page.getByRole("button", { name: "Nagrywaj" }).isDisabled(), "nothing is recorded without a running CPU");
  await shot("recorder");
}
