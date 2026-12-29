/**
 * What the user does in the ladder editor: one object for all of its parts.
 *
 * The class is built in layers, one file each in `editing/`: a layer uses only
 * the layers below it.
 */
import { Dragging } from "./editing/dragging.svelte";

export type { LadderDialog, SelectMode, LadderDrag } from "./editing/helpers";

export const ladder = new Dragging();
