# Wygląd aplikacji według IBM Carbon

Cel użytkownika (2026-12-29): IBM Carbon jako domyślny styl, motyw jasny i ciemny, własne komponenty tylko tam, gdzie
Carbon czegoś nie ma.

1. **Kolory i ikony** z oficjalnych pakietów IBM, zapisywane skryptem: Gray 10 (jasny) i Gray 100 (ciemny).
2. **Czcionki** IBM Plex Sans i Mono w aplikacji, bez pobierania z sieci (CSP bez zmian).
3. **Wspólne klasy** (przyciski, pola, tabele, karty, okna, menu) według specyfikacji Carbon.
4. **Widoki**: wspólna skala rozmiarów, bez zaokrągleń, ikony zamiast emoji.
5. **Własne**: LAD, schematy i wizualizacja, w kolorach z palety Carbon.

Decyzja: bez `carbon-components-svelte`, bo wymagałby przepisania około 130 działających widoków.
Poza zakresem: commit, wydanie, zmiany w Rust.
