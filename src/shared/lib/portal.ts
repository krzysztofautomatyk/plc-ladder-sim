/** Puts an element right into the page: what floats must not be cut off, or placed, by a box that it was written in. */
export function portal(node: HTMLElement) {
  document.body.append(node);
  return { destroy: () => node.remove() };
}
