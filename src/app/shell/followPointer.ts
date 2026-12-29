/** Calls `move` with the way from the start of a drag until the button is released. */
export function followPointer(start: PointerEvent, move: (dx: number, dy: number) => void, done?: () => void) {
  start.preventDefault();
  const onMove = (e: PointerEvent) => move(e.clientX - start.clientX, e.clientY - start.clientY);
  const onUp = () => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onUp);
    done?.();
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onUp);
}
