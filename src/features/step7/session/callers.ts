/** Brings the calls of a block up to its interface, in drafts of the blocks that call it. */
import { t } from "../../../shared/i18n/index.svelte";
import { dialogs } from "../../../shared/stores/dialogs.svelte";
import { plc } from "../../../shared/stores/plc.svelte";
import type { MirrorItem } from "../../../shared/types/mirror";
import { labelOf, mirror, placeName } from "../../mirror/mirror.svelte";
import { renewCalls } from "../model/calls";
import type { Session } from "./session.svelte";
import { sessions } from "./sessions.svelte";

export async function updateCallers(head: MirrorItem, session: Session): Promise<void> {
  const now = { ...head, body: session.body };
  const calls = mirror.callers.get(head.id) ?? [];
  const changed: string[] = [];
  const notes: string[] = [];
  for (const id of new Set(calls.map((c) => c.from))) {
    await mirror.load(id);
    const item = mirror.item(id);
    if (!item?.body) continue;
    // Part 0 is a call in a text.
    const texts = [...new Set(calls.filter((c) => c.from === id && !c.part).map((c) => placeName(c.network)))];
    if (texts.length) notes.push(t("Sprawdź ręcznie wywołanie w tekście: {0}, {1}", labelOf(item), texts.join(", ")));
    const draft = sessions.of(item)?.body ?? item.body;
    const done = renewCalls(draft, now);
    if (!done) continue;
    if (!sessions.can(item)) {
      notes.push(t("Tego bloku nie można zmieniać: {0}", labelOf(item)));
      continue;
    }
    sessions.open(item, item.body).set(done.body);
    changed.push(item.name);
    if (done.lost.length) notes.push(t("{0}: przepadło {1}", labelOf(item), done.lost.join(", ")));
  }
  session.faceKnown();
  if (!changed.length) {
    if (!notes.length) return void (plc.message = t("Wszystkie wywołania pasują do interfejsu bloku."));
    await dialogs.confirm({ title: t("Wywołania bloku „{0}”", head.name), text: t("Rysowane wywołania pasują. Te miejsca wymagają sprawdzenia:"), items: [...new Set(notes)], confirmLabel: t("OK") });
    return;
  }
  const agreed = await dialogs.confirm({
    title: t("Zaktualizowano wywołania w: {0}", changed.join(", ")),
    text: t("Zmiany czekają jako niezastosowane. Można je teraz zastosować razem z blokiem „{0}”, jako jedną zmianę.", head.name),
    items: [...new Set(notes)],
    confirmLabel: t("Zastosuj wszystkie ({0})", sessions.dirty.length),
    cancelLabel: t("Później"),
  });
  if (agreed) await sessions.applyAll();
}
