---
phase: 03
review: 03-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: fixed
    title: "Okno twierdzi \"File checked at startup\" i \"CHECK PASSED\", gdy przy starcie nie było czego sprawdzić"
  - id: WR-02
    severity: warning
    disposition: fixed
    title: "Żaden test nie zauważa, że okno w ogóle nie pyta o stan dziennika"
  - id: IN-01
    severity: info
    disposition: fixed
    title: "Log będący wiszącym symlinkiem daje stały, błędny komunikat"
  - id: IN-02
    severity: info
    disposition: skipped
    title: "Po wykryciu zmienionego lub brakującego pliku eksport nadal mówi \"Chain check passed.\""
  - id: IN-03
    severity: info
    disposition: fixed
    title: "Test nie pilnuje, że po \"pliku, który pojawił się później\" sesja już nigdy nie pisze"
  - id: IN-04
    severity: info
    disposition: fixed
    title: "\"version 1.0.3 or older\" obejmuje też buildy z tą poprawką"
  - id: IN-05
    severity: info
    disposition: fixed
    title: "`api.verifyAudit` nie ma już wywołań"
  - id: IN-06
    severity: info
    disposition: open
    title: "Obsługa kliknięć w oknie jest sprawdzana tylko skryptem spoza repozytorium, a `Refresh` praktycznie wcale"
open: 1
total: 8
recorded: 2026-12-25T09:12:40Z
---

IN-02 zostaje bez zmian, bo tekst eksportu ustala zatwierdzony UI-SPEC. IN-06 jest otwarte: przycisk `Refresh` sprawdzono po przeglądzie osobną próbą w oknie (krok 13 w `03-04-SUMMARY.md`), ale kliknięcia nadal nie mają testu w repozytorium, a `cut_back` nie był uruchamiany na Windows.
