# 261227-lad: edytor LAD jak w TIA Portal

Prośba: „przesuwać elementy, żeby się ładnie ustawiały, jak w TIA Portal”, wycinać i wklejać, bardziej przyjazne dialogi. Użytkownik zatwierdził wszystkie 9 punktów. To nowa funkcja poza etapem utwardzania, zlecona wprost (2026-12-27).

Zakres: tylko interfejs (TypeScript i Svelte). Rust, format programu i hash bez zmian. Wykonanie w głównej sesji, bez subagentów.

## Etap 1: edycja
1. Zaznaczanie: klik zaznacza, dwuklik lub Enter otwiera właściwości, Shift+klik dodaje. Strzałki chodzą po elementach, Alt+strzałki przesuwają. Panel ▲‹▼› znika.
2. Przeciąganie wskaźnikiem (nie HTML5 DnD, które Tauri przechwytuje) z miejscami wstawienia: szereg, gałąź, nowa gałąź, inna sieć, szyna cewek, także z paska instrukcji.
3. Schowek: wytnij, kopiuj, wklej, duplikuj, usuń; elementy i sieci, między programami. Nowe ID, wolne numery T/C w całym projekcie.
4. Układ: wspólna oś przewodu dla styków, bloków i gałęzi; wysokość gałęzi z zawartości.

## Etap 2: dialogi
5. Dialog właściwości: jedno pole adresu z podpowiedziami tagów, błędy na bieżąco, Enter/Escape, typ z ikon.
6. Edycja na schemacie: adres, PT, PV i operandy; fokus po wstawieniu.
7. Wspólny `Dialog.svelte`, teksty po polsku, bez `window.confirm` i `window.prompt`.

## Etap 3: wygoda
8. Menu kontekstowe; sieci: wstaw powyżej/poniżej, przenieś, zwiń.
9. Pasek z grupami i zawijaniem; błędy przy elemencie według reguł kompilatora.

## Zasady
- Czysta logika w `src/features/ladder/lib/` z testami; stan edycji w `ladderEditing.svelte.ts`, a nie w `plc.svelte.ts`.
- Kolejność elementów w sieci nie zmienia się przy okazji innej operacji (cewka w środku szeregu ma inne znaczenie niż na końcu).
- Każda operacja cofa się jednym Cofnij.

## Gotowe, gdy
Build, vitest, svelte-check 0/0, e2e i sprawdzenie w przeglądarce przechodzą.
