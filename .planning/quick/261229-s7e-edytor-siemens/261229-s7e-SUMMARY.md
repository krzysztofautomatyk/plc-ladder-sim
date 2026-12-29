---
status: complete
date: 2026-12-29
---

# Edytory bloków Siemens jak w TIA Portal

- **Ścieżki:** A to prosty ladder, B to `src/features/step7/`. `scripts/check-structure.mjs` (`PATHS`) nie pozwala im
  używać siebie nawzajem; nowa ścieżka to jedna linia.
- **LAD i FBD:** przeciąganie między networkami i z drzewa projektu, gałęzie, klawisze z TIA, instancje zakładane same,
  zamiana LAD ↔ FBD. **GRAPH:** schemat z gałęziami. **STL i SCL:** podpowiedzi, błędy, znajdź i zamień. **Interfejs:** tabela.
- **Nic nie otwiera się samo**, a pod ostatnim networkiem jest **Dodaj nowy network**, także w prostym ladderze.
- **Formaty wartości:** dziesiętnie, szesnastkowo, binarnie; metadana `tia:formats` w programie głównym, a w tabeli Watch
  pole `format`. Typ wartości przychodzi z Rust w `Probe`.
- **Symulator:** warunek GRAPH bez cewki ma własny wynik, zdarzenia i STL bez względu na wielkość liter, CALL z komentarzami.
- **Błędy znalezione przy sprawdzaniu:** usunięcie networku wywracało stronę, tło zakrywało kod STL i SCL pod wskaźnikiem,
  pole zmiennej zamykało następne, skróty wspólne z przeglądarką nie działały w wersji produkcyjnej.

Sprawdzone: build, vitest, svelte-check 0/0, struktura, `cargo fmt`, `clippy`, `cargo test`, e2e, zrzuty w Chrome.
Nie sprawdzono: natywnego okna (WKWebView, WebView2). Wartości na żywo oglądano w przeglądarce na danych podstawionych.
