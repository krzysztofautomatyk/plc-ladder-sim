/** Questions before the work of the user is thrown away for good: undo does not bring back a block that was reverted. */
import type { MenuItem } from "../../../shared/components/menu";
import { t } from "../../../shared/i18n/index.svelte";
import { dialogs } from "../../../shared/stores/dialogs.svelte";
import type { MirrorItem } from "../../../shared/types/mirror";
import { labelOf, mirror } from "../../mirror/mirror.svelte";
import { review, tiaSides } from "./review.svelte";
import type { Session } from "./session.svelte";
import { sessions } from "./sessions.svelte";

/** The changes that are not applied yet. */
export const askDiscard = (session: Session): Promise<boolean> =>
  dialogs.confirm({
    title: t("Porzucić zmiany w bloku „{0}”?", session.name),
    text: t("Przepadnie wszystko, co zmieniono od ostatniego „Zastosuj”. Tego nie można cofnąć."),
    confirmLabel: t("Porzuć zmiany"),
    danger: true,
  });

async function askRevert(item: MirrorItem): Promise<boolean> {
  const callers = [...new Set((mirror.callers.get(item.id) ?? []).map((c) => c.from))].flatMap((id) => mirror.items.get(id) ?? []).map(labelOf);
  const used = callers.length ? ` ${t("Wywołują go: {0}.", callers.slice(0, 5).join(", ") + (callers.length > 5 ? "…" : ""))}` : "";
  if (!item.made) {
    return review.show({
      name: item.name,
      ...(await tiaSides(item).then(({ before, after }) => ({ before: after, after: before }))),
      title: t("Cofnąć blok „{0}” do wersji z TIA Portal?", item.name),
      text: t("Przepadną wszystkie zmiany tego bloku zrobione w aplikacji, także te już zastosowane. Tego nie można cofnąć."),
      confirm: { label: t("Cofnij do TIA"), danger: true },
    });
  }
  return dialogs.confirm({
    title: t("Usunąć blok „{0}”?", item.name),
    text: t("Ten blok powstał w aplikacji, więc w TIA Portal nie ma wersji, do której można wrócić. Tego nie można cofnąć.") + used,
    confirmLabel: t("Usuń blok"),
    danger: true,
  });
}

/** Back to the version of TIA Portal; a block that was made here has none and can only be deleted. */
export const revertItem = (item: MirrorItem): MenuItem => ({
  label: item.made ? t("Usuń blok…") : t("Cofnij do TIA…"),
  icon: item.made ? "trash" : "undo",
  danger: true,
  disabled: !item.edited,
  title: item.edited ? undefined : t("Blok jest taki sam jak w TIA Portal"),
  run: async () => {
    if (await askRevert(item)) await sessions.revert(item);
  },
});
