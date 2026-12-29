# Ulepszenia po przeglądzie 1.13.0 i struktura bez god files

Cel użytkownika (2026-12-29): etapy 1, 2, 3, 5 i 6 planu z przeglądu, struktura katalogów bez god files, opisana tak,
żeby inni agenci AI mogli pracować dalej. Etap 4 (wydania i podpisy) nie jest częścią zlecenia.

1. **UI:** menu pod swoimi przyciskami, przełączanie myszą i klawiaturą, panel Modbus w ciemnym motywie, okno 1024×700.
2. **Dane:** nieczytelny projekt nie znika z obszaru roboczego, trwały zapis `.plcproj`, import TIA nie ginie po cichu.
3. **Symulacja:** wymuszony bit nie zostaje w pamięci, TON/TOF od zera, sterowanie S7 poza głównym wątkiem.
4. **Struktura:** limit długości pliku sprawdzany skryptem, podział plików Rust, store, App i CSS.
5. **Język i wydajność:** słownik PL/EN, licznik zmian zamiast serializacji, rzadsze zdarzenia, rysowanie widocznych sieci.
6. **Rozwój:** TP, CTUD i nowe typy, przykład S7 w aplikacji, ćwiczenia z oceną.
7. **Dokumentacja** struktury dla agentów AI.

Zlecenie etapu 6 znosi dla tego zadania zapis „bez nowych funkcji” z PROJECT.md.
Poza zakresem: porównanie z PLCSIM (wymaga Windows i licencji), commit, wydanie.
