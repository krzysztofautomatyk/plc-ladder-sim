---
phase: 01
review: 01-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: deferred
    title: "Po STOP interfejs dostaje `running: true` i nie dostaje już żadnej aktualizacji"
  - id: CR-02
    severity: critical
    disposition: open
    title: "Bloki w gałęzi równoległej wykonują się, choć do grupy nie dochodzi zasilanie"
  - id: CR-03
    severity: critical
    disposition: deferred
    title: "MOVE, MATH i CMP po cichu gubią numer bitu i operują na całym słowie"
  - id: CR-04
    severity: critical
    disposition: deferred
    title: "Dwa bloki z tym samym numerem timera lub licznika niszczą sobie stan, a kompilator to przyjmuje"
  - id: CR-05
    severity: critical
    disposition: deferred
    title: "Po FAULT interfejs nie dostaje obrazu procesu i pokazuje wyjścia sprzed błędu"
  - id: WR-01
    severity: warning
    disposition: open
    title: "Testy nie wykrywają usunięcia części nowych gwarancji cyklu życia"
  - id: WR-02
    severity: warning
    disposition: deferred
    title: "Błąd budowy runtime przechodzi w FAULT bez żadnego zdarzenia"
  - id: WR-03
    severity: warning
    disposition: open
    title: "`stop()` może nadpisać FAULT stanem STOP"
  - id: WR-04
    severity: warning
    disposition: open
    title: "Timery liczą nominalny cykl, więc odmierzają czas dłuższy od zadanego"
  - id: WR-05
    severity: warning
    disposition: open
    title: "Zapis pojedynczego bitu w słowie może skasować równoległy zapis z Modbus"
  - id: WR-06
    severity: warning
    disposition: open
    title: "Po zmianie nastawy w locie Q nie odpowiada ET ani CV"
  - id: WR-07
    severity: warning
    disposition: open
    title: "STOP/RUN i załadowanie programu zostawiają obraz T/C niezgodny ze stanem silnika"
  - id: WR-08
    severity: warning
    disposition: open
    title: "Kompilator nie odrzuca programów, których silnik nie wykonuje zgodnie z zapisem"
  - id: WR-09
    severity: warning
    disposition: open
    title: "Prawa szyna świeci przy fałszywym bloku OR, gdy network nie ma nic za blokiem"
  - id: WR-10
    severity: warning
    disposition: open
    title: "Upuszczenie instrukcji na gałąź równoległą wstawia ją gdzie indziej"
  - id: WR-11
    severity: warning
    disposition: open
    title: "Monitoring pokazuje 0 dla poprawnych adresów od 256 wzwyż"
  - id: WR-12
    severity: warning
    disposition: open
    title: "Logika może nadpisać diagnostyczne rejestry wejściowe"
  - id: IN-01
    severity: info
    disposition: open
    title: "Przekroczenie limitu czekania jest ciche, a ostrzeżenie w `ScanEvents` jest niepełne"
  - id: IN-02
    severity: info
    disposition: open
    title: "Nieudany start po FAULT kasuje diagnostykę błędu, a interfejs dalej pokazuje FAULT"
  - id: IN-03
    severity: info
    disposition: open
    title: "Komentarz testu zepsutego bytecode opisuje nieistniejącą ścieżkę"
  - id: IN-05
    severity: info
    disposition: open
    title: "Nieużywany prop `onChange` w `LadderElementHost`"
  - id: IN-06
    severity: info
    disposition: open
    title: "Fuzz kompilatora pokrywa mniej, niż sugeruje"
  - id: IN-07
    severity: info
    disposition: open
    title: "Nieużywany prop `onRemoveParallelGroup`"
  - id: IN-08
    severity: info
    disposition: open
    title: "`ondblclick` na komórce jest zbędne, a podwójne kliknięcie prawdopodobnie od razu zamyka edytor"
  - id: IN-09
    severity: info
    disposition: open
    title: "Komentarze w `memory.rs` wprowadzają w błąd"
  - id: IN-10
    severity: info
    disposition: open
    title: "ET timera zatrzymuje się na 65535 ms przy dłuższych nastawach"
  - id: IN-04
    severity: info
    disposition: fixed
    title: "Wyciszone ostrzeżenia a11y zasłaniają brak obsługi klawiaturą, część wyciszeń jest martwa"
open: 21
total: 27
recorded: 2026-12-24T13:31:29.787Z
---

# Phase 01: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | deferred | odłożone do fazy 2 decyzją użytkownika (SAFE-06) |
| CR-02 | critical | open | naprawa w osobnej sesji (uruchomiona 2026-12-24) |
| CR-03 | critical | deferred | decyzja użytkownika 2026-12-24: dołożyć do fazy 2 |
| CR-04 | critical | deferred | decyzja użytkownika 2026-12-24: dołożyć do fazy 2 |
| CR-05 | critical | deferred | decyzja użytkownika 2026-12-24: dołożyć do fazy 2 |
| WR-01 | warning | open | - |
| WR-02 | warning | deferred | odłożone do fazy 2 decyzją użytkownika (SAFE-07) |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| WR-06 | warning | open | - |
| WR-07 | warning | open | - |
| WR-08 | warning | open | - |
| WR-09 | warning | open | - |
| WR-10 | warning | open | - |
| WR-11 | warning | open | - |
| WR-12 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |
| IN-07 | info | open | - |
| IN-08 | info | open | - |
| IN-09 | info | open | - |
| IN-10 | info | open | - |
| IN-04 | info | fixed | `2577ac3`, `7eccfd3` (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
