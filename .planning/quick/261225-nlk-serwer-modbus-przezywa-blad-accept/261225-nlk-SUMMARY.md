---
phase: quick-261225-nlk
plan: 01
status: complete
completed: 2026-12-25
tags: [modbus, robustness, ui, testing]
requirements: [QUICK-261225-nlk]
key-files:
  created:
    - src/shared/stores/plc.modbusWatch.test.ts
  modified:
    - src-tauri/src/plc/modbus.rs
    - src/shared/stores/plc.svelte.ts
    - src/shared/lib/api.ts
    - src/shared/lib/api.test.ts
    - src/app/App.svelte
    - docs/MODBUS.md
commits: 2
---

# Quick Task 261225-nlk: Serwer Modbus przeżywa błąd accept i pokazuje powód

## Co zrobione (`401f63b`, `e5f6ed5`)

- `keep_accepting` w `modbus.rs` po błędzie `accept` próbuje znowu co sekundę. Podłączeni klienci działają dalej.
- `last_error` podaje powód, dopóki przyjmowanie nie działa przez całą sekundę bez błędu. W logach jest jedna linia na początku i jedna na końcu.
- Klient, który zniknął przed przyjęciem, nie jest błędem serwera.
- `watchModbus` w oknie pyta o stan serwera co sekundę. Wcześniej okno pytało tylko po kliknięciu, więc pokazywało "LISTENING" przy nieczynnym serwerze. Nowy powód trafia też na pasek komunikatów.

Serwer nie kończy się już sam przy żadnym błędzie `accept`, więc nie ma "powodu zatrzymania"; okno pokazuje powód, dla którego serwer nie przyjmuje połączeń.

## Testy

- RED: 3 testy Rust i 6 testów okna nie przeszły przed zmianą.
- GREEN: Rust 297/297, clippy, fmt, Vitest 473/473, svelte-check 0/0, build, `DOCS-OK`. Testy Modbus powtórzone 5 razy bez błędu.
- Próba kontrolna: podanie wątkowi serwera innego miejsca na powód nie przechodzi `running_server_reports_its_problem_in_the_status`. Cofnięta.

## Próba w aplikacji

Osobna kopia na macOS (`com.plc-ladder-sim.verify`, własny `HOME`, port 5031, build debug), limit 256 deskryptorów, 256 połączeń naraz. Kod z `401f63b`; `e5f6ed5` zmienia testy, mock przeglądarkowy i dwa komentarze.

| | `f4d4d4d`, przed poprawką | `401f63b` |
|---|---|---|
| Port przy braku deskryptorów | zamknięty | otwarty |
| Podłączony klient | rozłączony | obsługiwany |
| Nowy klient po zwolnieniu połączeń | odrzucony | obsłużony |
| Okno | nadal "LISTENING", bez powodu | "Too many open files (os error 24)", znika najwyżej 3,8 s po zwolnieniu |
| Port wpisywany w formularzu | bez zmian | bez zmian |

W pierwszym przebiegu nowej kopii jedno sprawdzenie nie przeszło, bo skrypt czytał okno, zanim powód zdążył zniknąć. Po poprawieniu skryptu przeszły wszystkie.

## Przegląd

Niezależny przegląd `401f63b`: GO. Poprawione w `e5f6ed5`: ostrzeżenia mocka w konsoli przeglądarki co sekundę, brak testu połączenia serwera ze stanem, dwa nieaktualne komentarze.

Zostawione świadomie:
- Błędy "klient zniknął" są ponawiane bez przerwy. Gdyby system zwracał je bez końca, serwer zajmowałby rdzeń. Nie ma dowodu, że tak się dzieje.
- Przez najwyżej 4 s zmiany portu okno może pokazywać "STOPPED", bo serwer wtedy naprawdę stoi.

## Nie sprawdzone

- Windows, Linux i CI (po push).
- Liczba połączeń nadal nie ma limitu, a bezczynne nie są rozłączane. Klient, który zajmie wszystkie, blokuje nowych, ale nie wyłącza serwera.

## Odstępstwa

- Bez subagentów planner i executor, zgodnie z zasadą oszczędzania limitu w `CLAUDE.md` użytkownika. Przegląd zrobił osobny agent.
