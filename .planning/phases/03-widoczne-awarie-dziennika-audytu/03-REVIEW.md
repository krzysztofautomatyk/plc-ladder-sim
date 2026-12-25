---
phase: 03-widoczne-awarie-dziennika-audytu
reviewed: 2026-12-25T08:57:44Z
depth: deep
files_reviewed: 24
files_reviewed_list:
  - src-tauri/src/audit.rs
  - src-tauri/src/lib.rs
  - src-tauri/src/commands.rs
  - src/app/App.svelte
  - src/app/app.css
  - src/features/audit/AuditBanner.svelte
  - src/features/audit/AuditNoticeBlock.svelte
  - src/features/audit/AuditPanel.svelte
  - src/shared/lib/api.ts
  - src/shared/lib/auditText.ts
  - src/shared/lib/types.ts
  - src/shared/stores/plc.svelte.ts
  - src/features/audit/AuditBanner.test.ts
  - src/features/audit/AuditPanel.test.ts
  - src/shared/lib/auditText.test.ts
  - src/shared/lib/api.test.ts
  - src/shared/stores/plc.audit.test.ts
  - vitest.config.ts
  - docs/ARCHITECTURE.md
  - docs/SETUP.md
  - README.md
  - SECURITY.md
  - .github/copilot-instructions.md
  - .github/instructions/rust.instructions.md
findings:
  critical: 0
  warning: 2
  info: 5
  total: 7
  necessity: 0
status: issues_found
---

# Faza 3: raport z przeglądu kodu

**Zakres:** `git diff 14ab77e..HEAD`, głębokość deep
**Status:** issues_found
**Werdykt:** NO-GO (dwa ostrzeżenia do poprawienia przed zamknięciem fazy; oba to małe zmiany)

## Summary

Nie znalazłem ścieżki, która traci, skraca lub nadpisuje bajty, których aplikacja nie zapisała (poza pomijalnym przypadkiem prefiksu, opisanym niżej). Problemy dotyczą prawdziwości jednego tekstu w oknie i luki w testach.

Sprawdzone przez uruchomienie, na kopii w scratchpadzie (usuniętej po pracy razem z katalogiem target; worktree bez zmian):

- istniejące testy: `cargo test --lib audit::` 30/30, `vitest` 450/450 (31 plików);
- eksperymenty: log jako wiszący symlink, restart po usunięciu logu, zamknięcie po powrocie dysku bez nowej akcji, nieczytelna linia w środku, koszt dopisania zaległości;
- mutacje: 3 we froncie, 6 w `audit.rs`.

Nie uruchamiałem: aplikacji, `svelte-check`, `clippy`, niczego na Windows i Linux.

Odpowiedzi na główne pytania z zlecenia:

| Temat | Wynik |
|---|---|
| `set_len`, create, write | `set_len` jest tylko w `cut_back` i obcina wyłącznie prefiks linii właśnie zapisywanej, po ponownym sprawdzeniu przez ten sam uchwyt. Plik tworzy tylko `create_new`. Częściowy zapis, błąd po zapisaniu całej linii, plik pusty lub krótszy niż 128 bajtów, brak końcowego `\n`, CRLF i zwykły symlink są obsłużone poprawnie. BOM daje przerwę w linii 1 (tak samo jak przed fazą). Okna wyścigu (podmiana lub druga kopia między sprawdzeniem a zapisem) trwają mikrosekundy i nie usuwają danych. |
| Obcy urwany prefiks | Każda linia zaczyna się od `{"id":"` i losowego UUID, więc przypadkowo pasować może w praktyce najwyżej 7 bajtów wstępu JSON (dalej 1/16 na znak) albo samo `\n`. Obcięcie takiego fragmentu nie niesie informacji. Akceptowalne, czytałem. |
| Blokady i I/O | Wątek skanu nie dotyka `AuditTrail` (grep). Komendy są synchroniczne, więc wolny dysk blokuje okno przy `record`, tak jak przed fazą; dochodzi `metadata` i odczyt ok. 128 bajtów. `status()` nie dotyka pliku. |
| Pamięć i koszt odpytywania | Brak dodatkowego wzrostu pamięci (wpisy i tak są w pamięci). Dopisanie 10 000 zaległych wpisów zajęło ok. 0,4 s (profil testowy), 1000 ok. 37 ms. Nie jest to realny problem przy wpisach z ręcznych akcji. |
| Wyścigi w store | `refreshAudit` i polling trzymają jedno żądanie naraz; klucze `Hide` z `outage` działają. Nie znalazłem błędu. |

## Warnings

### WR-01: Okno twierdzi "File checked at startup" i "CHECK PASSED", gdy przy starcie nie było czego sprawdzić

**File:** `src/shared/lib/auditText.ts:142`, `src/shared/lib/auditText.ts:181`, `src/shared/lib/auditText.ts:191-193`, `src-tauri/src/audit.rs:65-77`, `src-tauri/src/audit.rs:382-397`

**Issue:** `AuditStatus` nie mówi, czy plik w ogóle został przeczytany. Stan "nie było pliku" wygląda dla okna identycznie jak "plik przeczytany i poprawny".

Scenariusz: użytkownik ma dziennik, ktoś usuwa `audit_trail.jsonl` (albo katalog danych jest inny lub pusty po przeniesieniu konta). Po starcie `open` zwraca `new`, `APPLICATION_START` tworzy nowy plik. Widok Audit trail pokazuje zielone `CHECK PASSED` oraz `File checked at startup: <path>. The check finds entries changed or removed inside the file...`, a eksport mówi `Chain check passed.` Żaden plik nie został sprawdzony, a użytkownik nie ma jak zauważyć, że historia zniknęła. To samo przy zwykłym pierwszym uruchomieniu i po odzyskaniu z awarii katalogu (`audit.rs:382-386`, gdzie odczyt jest w ogóle pomijany).

D-25 uzasadnia pozostawienie `CHECK PASSED` tym, że "plik sprawdzono przy starcie". Decyzja nie przewidziała stanu, w którym pliku nie było. `docs/ARCHITECTURE.md` mówi, że usunięty plik jest przyjmowany jako nowy log, ale okno mówi coś przeciwnego.

**Potwierdzenie:** uruchomione po stronie backendu (usunięcie pliku i restart daje `problem: null, break_line: null`); teksty dla takiego stanu przeczytane w kodzie, a ich renderowanie obejmuje istniejący test "passes a checked file and names it".

**Fix:** dodać do `AuditStatus` informację z `open`, np. `checked: bool` (`true` tylko po udanym `std::fs::read`). Przy `checked == false` nie pisać "File checked at startup", tylko np. `No log file was found at startup; this session started a new one: {path}.` Badge i tekst eksportu w tym stanie nie powinny mówić o zdanym sprawdzeniu pliku (np. `NEW LOG` zamiast `CHECK PASSED`; to wymaga dopisania wiersza w 03-UI-SPEC).

```rust
pub struct AuditStatus {
    // ...
    /// The file was there at start-up and was read.
    pub checked: bool,
}
```

### WR-02: Żaden test nie zauważa, że okno w ogóle nie pyta o stan dziennika

**File:** `src/app/App.svelte:35`, `src/features/audit/AuditBanner.test.ts:46`, `src/features/audit/AuditPanel.svelte:36`, `src/features/audit/AuditPanel.svelte:40`, `src-tauri/src/lib.rs:139`

**Issue:** Po usunięciu linii `plc.watchAudit();` z `App.svelte` przechodzi 450/450 testów, a cała funkcja fazy przestaje działać: nie ma paska, nie ma badge'y, awaria zapisu przechodzi po cichu. Test paska sam woła `plc.watchAudit()`, a render SSR nie uruchamia `onMount`. Tak samo przechodzą testy po odpięciu `plc.exportAudit()` i `plc.refreshAudit()` w `AuditPanel.svelte` (z eksportem zastąpionym stałym tekstem "Chain check passed.") i po podaniu pustego `onHide` w `App.svelte`. Rejestracji `get_audit_status` w `lib.rs` też nic nie sprawdza (czytałem).

**Potwierdzenie:** uruchomione (trzy mutacje na kopii, każda 450/450).

**Fix:** dodać test, który montuje `App` z uruchomionym `onMount` albo wydziela start powłoki do testowalnej funkcji i sprawdza, że `api.getAuditStatus` zostało wywołane; analogicznie dla obsługi `Export report`. Dla IPC wystarczy test porównujący nazwy komend z `api.ts` z listą `generate_handler!`.

## Info

### IN-01: Log będący wiszącym symlinkiem daje stały, błędny komunikat

**File:** `src-tauri/src/audit.rs:264-273`, `src-tauri/src/audit.rs:394-397`, `docs/SETUP.md:159`

**Issue:** Gdy `audit_trail.jsonl` jest symlinkiem do nieistniejącego celu (np. dysk zewnętrzny niezamontowany albo nowy, pusty cel), `read` daje `NotFound`, a `create_new` daje `AlreadyExists`. Każde uruchomienie kończy się `Audit log file cannot be read` z `the file appeared after the app started, so it was not loaded`. SETUP mówi, że wystarczy restart, a restart nic nie zmienia. Przed fazą aplikacja tworzyła cel symlinku. Awaria nie jest cicha, a przypadek jest rzadki.

**Potwierdzenie:** uruchomione (3 kolejne starty, ten sam stan, cel nie powstał).

**Fix:** w gałęzi `NotFound` w `open` sprawdzić `std::fs::symlink_metadata(&path)`; jeśli istnieje, ustawić `Unreadable` z błędem odczytu (bez tworzenia pliku).

### IN-02: Po wykryciu zmienionego lub brakującego pliku eksport nadal mówi "Chain check passed."

**File:** `src/shared/lib/auditText.ts:179-183`, `src-tauri/src/audit.rs:289-293`

**Issue:** Gdy przyczyną jest `changed` lub `missing`, aplikacja wie, że plik na dysku nie odpowiada temu, co zostawiła, a raport JSON ma `chain_valid: true`, wpis `EXPORT_AUDIT` ma `valid=true`, komunikat zaś mówi `Chain check passed. Entries not saved to the log file: k.` Sprawdzone są tylko wpisy w pamięci. To świadoma decyzja z UI-SPEC (W, plik zmieniony traktowany jak W), ale raport oddany komuś jako dowód nie niesie śladu, że plik zmieniono.

**Potwierdzenie:** czytałem.

**Fix (do decyzji):** dla `changed` i `missing` inny tekst, np. `Chain check passed for the entries in memory; the log file no longer matches them.`

### IN-03: Test nie pilnuje, że po "pliku, który pojawił się później" sesja już nigdy nie pisze

**File:** `src-tauri/src/audit.rs:271`, test `file_that_appears_in_a_created_folder_is_left_alone` (`audit.rs:1319`)

**Issue:** Po usunięciu `self.usage = FileUse::Never;` wszystkie 30 testów przechodzi. Wtedy po zniknięciu obcego pliku następny wpis założyłby nowy log, choć okno mówi "Nothing is written to it".

**Potwierdzenie:** uruchomione (mutacja).

**Fix:** w tym teście usunąć obcy plik, zapisać wpis i sprawdzić `!path.exists()`. Przy okazji: kod `cut_back` z osobnym uchwytem istnieje dla Windows, a `ci.yml` uruchamia `cargo test` tylko na Ubuntu, więc ta semantyka nie jest nigdzie testowana.

### IN-04: "version 1.0.3 or older" obejmuje też buildy z tą poprawką

**File:** `docs/ARCHITECTURE.md:267`

**Issue:** `package.json` i `tauri.conf.json` tego drzewa nadal mają `1.0.3`, więc build ze zmianami fazy 3 przedstawia się numerem, o którym dokumentacja mówi, że rozwidla łańcuch.

**Potwierdzenie:** czytałem.

**Fix:** przy wydaniu podbić wersję albo napisać "released versions up to 1.0.3".

### IN-05: `api.verifyAudit` nie ma już wywołań

**File:** `src/shared/lib/api.ts:142`

**Issue:** Widok bierze stan z `get_audit_status`, więc metoda jest martwa (`git grep` znajduje tylko definicję).

**Potwierdzenie:** grep.

**Fix:** usunąć metodę z `api.ts`; komenda `verify_audit_chain` może zostać.

---

_Reviewed: 2026-12-25T08:57:44Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_

**Werdykt: NO-GO** (WR-01 i WR-02 do poprawienia przed zamknięciem fazy)
