/** Puts looks onto a drawing. What a look does not say goes back to what the drawing says. */
import { colorOf } from "../hmi";
import type { Built } from "./svg";
import type { Look } from "../types";

const PERIOD = 1000;

const style = (el: SVGElement, name: string, value: string | undefined) => {
  if (value === undefined) el.style.removeProperty(name);
  else if (el.style.getPropertyValue(name) !== value) el.style.setProperty(name, value);
};

export function moved(look: Look | undefined): string | undefined {
  const { dx = 0, dy = 0, turn = 0 } = look ?? {};
  const steps = [dx || dy ? `translate(${dx}px, ${dy}px)` : "", turn ? `rotate(${turn}deg)` : ""].filter(Boolean);
  return steps.length ? steps.join(" ") : undefined;
}

/** Everything that blinks goes on and off at the same time. */
export function blinks(el: Element, on: boolean) {
  if (el.classList.contains("hmi-blink") === on) return;
  el.classList.toggle("hmi-blink", on);
  style(el as SVGElement, "animation-delay", on ? `-${Math.round(performance.now() % PERIOD)}ms` : undefined);
}

export function paint(built: Built, looks: Map<string, Look>) {
  // The whole item first: what a layer says about itself is stronger.
  const colours = new Map<SVGElement, { fill?: string; stroke?: string }>();
  const texts = new Map<SVGElement, string>();
  const layers = [...built.parts].sort(([a], [b]) => Number(a !== "") - Number(b !== ""));
  for (const [id, part] of layers) {
    const look = looks.get(id);
    const [fill, stroke] = [colorOf(look?.fill), colorOf(look?.stroke)];
    for (const el of part.fills) colours.set(el, { ...colours.get(el), ...(fill ? { fill } : {}) });
    for (const el of part.strokes) colours.set(el, { ...colours.get(el), ...(stroke ? { stroke } : {}) });
    for (const { el, was } of part.texts) texts.set(el, look?.text ?? texts.get(el) ?? was);
    // Of the whole item the page takes care: its label moves as well.
    if (!id) continue;
    style(part.frame, "display", look?.hide ? "none" : undefined);
    style(part.frame, "opacity", look?.opacity === undefined ? undefined : String(look.opacity));
    style(part.frame, "transform", moved(look));
    style(part.frame, "transform-box", moved(look) ? "fill-box" : undefined);
    style(part.frame, "transform-origin", moved(look) ? "center" : undefined);
    blinks(part.frame, !!look?.blink);
  }
  for (const [el, { fill, stroke }] of colours) {
    style(el, "fill", fill);
    style(el, "stroke", stroke);
  }
  for (const [el, text] of texts) if (el.textContent !== text) el.textContent = text;
}
