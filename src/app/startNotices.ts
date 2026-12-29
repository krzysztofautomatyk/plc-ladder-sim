/** A crash of the last run, or a file that was damaged: the user should not have to look for it in the log. */
import { t } from "../shared/i18n/index.svelte";
import { api } from "../shared/ipc/api";
import { plc } from "../shared/stores/plc.svelte";

export async function tellStartNotices() {
  const res = await api.getStartNotices();
  if (!res.ok || !res.data) return;
  const { recovered, crash } = res.data;
  if (recovered.length) {
    plc.problem = t(
      "Plik {0} był uszkodzony, więc wczytano jego poprzednią wersję. Sprawdź, czy nie brakuje ostatnich zmian.",
      recovered.join(", "),
    );
  }
  if (crash) {
    plc.problem = t(
      "Poprzednie uruchomienie skończyło się awarią. Opis jest w pliku {0}. Pomoc → Zapisz diagnostykę… zbiera wszystko do zgłoszenia.",
      crash,
    );
  }
}
