/** Fronts of the devices, from the TIA Portal of the user and from GSD files. */
import { api } from "../../../shared/ipc/api";
import type { DevicePicture } from "../../../shared/types/mirror";

export interface DrawnPicture {
  id: string;
  width: number;
  height: number;
  shapes: NonNullable<DevicePicture["shapes"]>;
  /** A bitmap as one path for each colour. */
  areas: { d: string; fill: string }[];
}

/** The pixels of a bitmap in lines of one colour. The page may not load images. */
export function areasOf(picture: DevicePicture): DrawnPicture["areas"] {
  if (!picture.pixels) return [];
  const data = Uint8Array.from(atob(picture.pixels), (c) => c.charCodeAt(0));
  const { width, height } = picture;
  const colour = (x: number, y: number) => {
    const at = (y * width + x) * 4;
    return `#${[data[at]!, data[at + 1]!, data[at + 2]!].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
  };
  const paths = new Map<string, string>();
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; ) {
      const fill = colour(x, y);
      let end = x + 1;
      while (end < width && colour(end, y) === fill) end++;
      paths.set(fill, `${paths.get(fill) ?? ""}M${x} ${y}h${end - x}v1h${x - end}z`);
      x = end;
    }
  }
  return [...paths].map(([fill, d]) => ({ d, fill }));
}

class Pictures {
  all = $state.raw<DrawnPicture[]>([]);
  private byModel = $state.raw(new Map<string, DrawnPicture>());
  private asked = "";

  of(model: string): DrawnPicture | undefined {
    return this.byModel.get(model);
  }

  async load(id: string, models: string[]) {
    const wanted = [...new Set(models)].filter(Boolean).sort();
    const key = `${id}\n${wanted.join("\n")}`;
    if (!id || key === this.asked) return;
    this.asked = key;
    const res = await api.tiaPictures(id, wanted);
    // Without pictures the devices have their symbols; that is no fault to tell.
    if (this.asked !== key) return;
    const found = Object.entries(res.ok ? (res.data ?? {}) : {});
    const all = found.map(([model, p], i): [string, DrawnPicture] => [
      model,
      { id: `device-front-${i}`, width: p.width, height: p.height, shapes: p.shapes ?? [], areas: areasOf(p) },
    ]);
    this.byModel = new Map(all);
    this.all = all.map(([, p]) => p);
  }
}

export const pictures = new Pictures();
