---
phase: quick-261227-szy
plan: 01
status: complete
completed: 2026-12-27
requirements: [QUICK-261227-szy]
---

# Szybsze programowanie w LAD

Nowe funkcje zlecił użytkownik. To świadomy wyjątek od etapu „bez nowych funkcji”.

## Zrobione
1. Watch z drabinki: klawisz A, menu elementu, przeciąganie na grupę (2eec710).
2. Tag tworzony w trakcie pisania adresu i podpowiedź pierwszego wolnego adresu (2eec710).
3. Tab i Shift+Tab prowadzą przez adresy sieci (2eec710).
4. Zamiana adresu w całym projekcie, najpierw z listą miejsc (5f6f58f).
5. Gotowe sieci i własne szablony (5f6f58f).
6. Kopie sieci z kolejnymi adresami (5f6f58f).
7. „Dlaczego nie działa?”: panel pod schematem zamiast okna, żeby sieć była widoczna.
8. Wykres sygnałów w Watch, zapisywany przez silnik po każdym skanie (`plc/trace.rs`).

## Sprawdzenie
vitest 802/802, svelte-check 0/0, fmt i clippy czyste, cargo test 413 (3 pominięte), e2e 62 kontrole.
W oknie desktopowym (macOS, WebKit) z prawdziwym silnikiem: wykres pokazał TON 2 s co do skanu, panel wskazał właściwy styk, przeciąganie do Watch działa, jasny i ciemny motyw.
Poprawka położenia komunikatu nad panelem i Enter w oknie kopii: sprawdzone w Chrome (e2e), nie w oknie desktopowym.

## Ograniczenia
- Zamiana adresu nie zmienia mapy Modbus.
- Cofnięcie zmian na schemacie nie przywraca tagów.
- Wykres: najwyżej 16 sygnałów i 12 000 skanów, wybór nie jest zapisywany w projekcie, w podglądzie w przeglądarce brak próbek.
- Okna Windows i Linux niesprawdzone.
