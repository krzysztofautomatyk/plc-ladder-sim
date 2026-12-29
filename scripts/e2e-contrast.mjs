/**
 * Texts of the open page that are hard to read: less contrast than WCAG AA asks for (4.5:1, large text 3:1),
 * or smaller than 12 px. Measured on the drawn page, so a colour that a view mixes itself counts too.
 * Disabled controls and texts inside drawings (SVG) are left out; src/app/styles/look.test.ts checks the latter.
 *
 * @param {import("playwright-core").Page} page
 * @returns {Promise<string[]>} one line for each kind of text
 */
export function hardToRead(page) {
  return page.evaluate(() => {
    const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    const seen = new Map();
    /** Any CSS colour as [r, g, b, a]. */
    const rgba = (css) => {
      if (!seen.has(css)) {
        canvas.clearRect(0, 0, 1, 1);
        canvas.fillStyle = css;
        canvas.fillRect(0, 0, 1, 1);
        const [r, g, b, a] = canvas.getImageData(0, 0, 1, 1).data;
        seen.set(css, [r, g, b, a / 255]);
      }
      return seen.get(css);
    };
    const over = (top, a, below) => below.map((c, i) => top[i] * a + c * (1 - a));
    const light = (c) => {
      const [r, g, b] = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const ratio = (a, b) => {
      const [x, y] = [light(a), light(b)].sort((p, q) => q - p);
      return (x + 0.05) / (y + 0.05);
    };
    const found = new Set();
    for (const el of document.querySelectorAll("body *")) {
      if (el.closest("svg, :disabled, [aria-disabled=true], [inert], option")) continue;
      const field = el.matches("input:not([type=checkbox], [type=radio], [type=file], [type=color], [type=range]), textarea, select");
      const text = field ? el.value || el.placeholder : [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join("").trim();
      if (!text || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      const box = el.getBoundingClientRect();
      if (box.width < 2 || box.height < 2 || box.bottom < 0 || box.top > innerHeight || box.right < 0 || box.left > innerWidth) continue;
      const chain = [];
      for (let e = el; e; e = e.parentElement) chain.unshift(getComputedStyle(e));
      let back = [255, 255, 255];
      let seenThrough = 1;
      for (const style of chain) {
        seenThrough *= Number(style.opacity);
        const [r, g, b, a] = rgba(style.backgroundColor);
        back = over([r, g, b], a * seenThrough, back);
      }
      const style = field && !el.value ? getComputedStyle(el, "::placeholder") : chain.at(-1);
      const [r, g, b, a] = rgba(style.color);
      const contrast = ratio(over([r, g, b], a * seenThrough, back), back);
      const size = parseFloat(chain.at(-1).fontSize);
      const large = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 600);
      const name = `${el.tagName.toLowerCase()}.${[...el.classList].filter((c) => !c.startsWith("svelte-")).join(".")} in .${[...(el.parentElement?.classList ?? [])].filter((c) => !c.startsWith("svelte-")).join(".")} "${text.slice(0, 24)}"`;
      if (contrast < (large ? 3 : 4.5) - 0.01) found.add(`${contrast.toFixed(2)}:1 ${name}`);
      if (size < 12) found.add(`${size}px ${name}`);
    }
    return [...found];
  });
}

/** The same for every page that the side panel leads to. */
export async function hardToReadInProject(page) {
  const items = page.locator(".nav-item:visible");
  const found = new Set();
  for (let i = 0; i < (await items.count()); i++) {
    await items.nth(i).click();
    await page.waitForTimeout(80);
    for (const line of await hardToRead(page)) found.add(line);
  }
  return [...found];
}
