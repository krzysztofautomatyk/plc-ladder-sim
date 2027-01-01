/** Asks for the picture of a change: a block before and after. The window that draws it belongs to the comparison. */
import type { MirrorBody, MirrorItem } from "../../../shared/types/mirror";
import { mirror } from "../../mirror/mirror.svelte";
import { sessions } from "./sessions.svelte";

export interface Review {
  title: string;
  text?: string;
  name: string;
  before: MirrorItem | null;
  after: MirrorItem | null;
  confirm?: { label: string; danger?: boolean };
}

class ReviewStore {
  asked = $state.raw<{ review: Review; answer: (yes: boolean) => void } | null>(null);

  /** True when the user agreed; without `confirm` there is nothing to agree to. */
  show(review: Review): Promise<boolean> {
    this.reply(false);
    return new Promise((answer) => (this.asked = { review, answer }));
  }
  reply(yes: boolean) {
    const { asked } = this;
    this.asked = null;
    asked?.answer(yes);
  }
}
export const review = new ReviewStore();

const withBody = (item: MirrorItem, body: MirrorBody | undefined): MirrorItem | null => (body ? { ...item, body } : null);

/** The block as the project has it and its draft. */
export async function draftSides(head: MirrorItem) {
  await mirror.load(head.id);
  const item = mirror.item(head.id) ?? head;
  return { before: withBody(item, item.body), after: withBody(item, sessions.of(item)?.body ?? item.body) };
}
/** The block as TIA Portal has it, nothing for a new one, and as it is here with its draft. */
export async function tiaSides(head: MirrorItem) {
  const { after } = await draftSides(head);
  const item = mirror.item(head.id) ?? head;
  return { before: item.edited ? withBody(item, item.original ?? undefined) : withBody(item, item.body), after };
}
