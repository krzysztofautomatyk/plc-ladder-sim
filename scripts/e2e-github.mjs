// The view of GitHub with the repository in memory (src/shared/ipc/mockGithub.ts). Part of scripts/e2e.mjs.
export async function checkGithub(page, check) {
  page.setDefaultTimeout(8000);
  await page.locator("[data-command=github]").click();
  await page.getByLabel("Token dostępu").fill("ghp_test");
  await page.getByRole("button", { name: "Zaloguj tokenem" }).click();
  await page.getByText("Zalogowano jako demo").waitFor();
  check((await page.locator("input[type=password]").count()) === 0, "the token does not stay in the window");

  const name = page.getByLabel("Nazwa repozytorium");
  await name.fill("zła nazwa");
  const publish = page.getByRole("button", { name: "Utwórz repozytorium i wyślij" });
  check(await publish.isDisabled(), "a name that GitHub does not allow is refused");
  await name.fill("pompa");
  check(await page.getByLabel(/Prywatny/).isChecked(), "a new repository is private by default");
  await publish.click();
  await page.getByText("Wysłano na GitHub.").waitFor();
  check((await page.locator(".version").count()) === 1, "the first version is in the history");
  check((await page.locator(".status-link").innerText()).includes("aktualny"), "the status bar says that all is sent");
  await page.setViewportSize({ width: 1024, height: 700 });
  const fits = await page.evaluate(() => {
    const boxes = [...document.querySelectorAll(".statusbar .status-item")].filter((e) => e.offsetWidth).map((e) => e.getBoundingClientRect());
    return !boxes.some((b, i) => i && b.left < boxes[i - 1].right - 1) && boxes.at(-1).right <= innerWidth;
  });
  check(fits, "the status bar fits with GitHub in it at 1024 px");
  await page.setViewportSize({ width: 1440, height: 900 });

  // A new program is a change, and becomes the next version.
  await page.locator(".app-menubar button", { hasText: /^Project$/ }).click();
  await page.getByRole("menuitem", { name: /^New PLC Program/ }).click();
  await page.locator("[data-command=save]").click();
  await page.locator("[data-command=github]").click();
  await page.getByText("Zmiany od ostatniej wersji").waitFor();
  await page.locator("section .what").first().waitFor();
  await page.getByLabel("Co się zmieniło").fill("Nowy program");
  await page.getByRole("button", { name: "Tylko zapisz wersję" }).click();
  await page.getByText("Brak zmian.").waitFor();
  check((await page.locator(".version .tia-badge").innerText()) === "niewysłana", "a version that was only saved is marked");
  await page.getByRole("button", { name: "Wyślij wersje: 1" }).click();
  await page.getByText("Wysłano na GitHub.").waitFor();
  await page.locator(".version", { hasText: "Nowy program" }).click();
  await page.locator(".detail .what").first().waitFor();
  check(true, "a version shows what it has changed");
  if (process.env.E2E_SHOTS) await page.screenshot({ path: `${process.env.E2E_SHOTS}/github.png` });
  await page.locator(".version", { hasText: "Pierwsza wersja projektu" }).click();
  await page.getByRole("button", { name: "Przywróć tę wersję" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Przywróć" }).click();
  await page.getByText(/^Przywrócono/).waitFor();
  check((await page.locator(".version").count()) === 2, "going back keeps the whole history");

  // Two branches side by side, drawn as ladder.
  await page.getByRole("button", { name: "Porównaj wersje" }).click();
  await page.getByLabel("Po prawej (po)").selectOption("branch:proba");
  const rows = page.locator("article.row");
  await rows.first().waitFor();
  await page.waitForFunction(() => document.querySelectorAll('article.row[data-kind="changed"] .mark.added').length === 1);
  check((await page.locator(".half.before .mark.added, .half.after .mark.removed").count()) === 0, "what came is marked only on the right, what went only on the left");
  check((await page.locator("article.row[data-kind=changed] li").allTextContents()).some((text) => /Czas PT: 2 s → 5 s/.test(text)), "a changed value is said in words as well");
  check((await page.locator("article.row[data-kind=added] .half.empty").count()) === 1 && (await page.locator("article.row[data-kind=removed] .half.empty").count()) === 1, "a network of one side has an empty place on the other");
  const level = await page.evaluate(() => [...document.querySelectorAll("article.row")].every((row) => {
    const [a, b] = [...row.querySelectorAll(".half")].map((half) => half.getBoundingClientRect());
    return Math.abs(a.top - b.top) < 1 && Math.abs(a.height - b.height) < 1 && Math.abs(a.width - b.width) < 1;
  }));
  const whole = await page.evaluate(() => [...document.querySelectorAll('article.row[data-kind="changed"] .half')].slice(0, 2).every((half) => half.scrollWidth <= half.clientWidth + 1));
  if (!whole) console.log(await page.evaluate(() => [...document.querySelectorAll("article.row .half")].map((half) => [half.parentElement.dataset.scale, half.clientWidth, half.scrollWidth])));
  check(whole, "a network is made smaller until all of it fits");
  check(level, "both sides of a network stand level");
  if (process.env.E2E_SHOTS) {
    await page.screenshot({ path: `${process.env.E2E_SHOTS}/compare.png` });
    await page.evaluate(() => (document.documentElement.dataset.theme = "dark"));
    await page.screenshot({ path: `${process.env.E2E_SHOTS}/compare-dark.png` });
    await page.evaluate(() => (document.documentElement.dataset.theme = "light"));
  }
  const before = await rows.count();
  await page.getByLabel("Pokaż też sieci bez zmian").check();
  check((await rows.count()) > before, "networks that are the same can be shown");
  await page.getByRole("button", { name: "Następna zmiana" }).click();
  check((await page.locator(".steps .at").innerText()).startsWith("1 / "), "the changes can be gone through one by one");
  await page.getByRole("button", { name: "Tagi" }).click();
  check((await page.locator("td.come").allInnerTexts()).join() === "Zmieniony opis", "only the changed cell of a tag has a colour");
  await page.getByLabel("Po lewej (przed)").selectOption("branch:proba");
  await page.getByText("Obie strony są takie same.").waitFor();
  await page.getByRole("button", { name: "Zamknij porównanie" }).click();
  await page.locator(".version").first().waitFor();
  check(true, "closing the comparison goes back to the versions");
}
