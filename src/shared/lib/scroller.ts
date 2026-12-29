/** The element that scrolls around another one. */
export function scrollerOf(el: Element | null | undefined): Element {
  for (let at = el?.parentElement; at; at = at.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(at).overflowY)) return at;
  }
  return document.scrollingElement ?? document.documentElement;
}
