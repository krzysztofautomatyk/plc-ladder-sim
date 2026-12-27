# Phase 5: Raport końcowy

**Data:** 2026-12-27. **Zakres:** prototyp na symulatorze, tylko do odczytu. Bez zapisu do sterowników, wdrożenia i push.

## Werdykt

| Etap | Werdykt | Warunki |
|---|---|---|
| Prototyp na symulatorze, lokalnie | **GO** | — |
| Wydanie instalatora z tą cechą | **CONDITIONAL GO** | testy na macOS i Linuksie, próba wielogodzinna, teksty licencji w instalatorze |
| Produkcja lub prawdziwy sterownik | **NO-GO** | poza zakresem; brak HIL, oceny ryzyka obiektu, TLS i OAuth |

Stan w GSD: weryfikacja 22/22, `passed`. Dwa zakazy z `05-VERIFICATION.md` użytkownik potwierdził 2026-12-27 (`05-UAT.md`); faza zamknięta.

## Wymagania

| ID | Wynik | Dowód |
|---|---|---|
| MCP-01 SDK, MSRV, licencje | PASS | `rmcp` 3.17.0, Apache-2.0; 23 nowe pakiety na licencjach permisywnych; `cargo +1.88.0 check` kod 0; `cargo audit --deny warnings` kod 0; `cargo tree` bez cechy nie ma `rmcp` |
| MCP-02 Domyślnie wyłączony | PASS | `start_with_a_bad_file_*`, `start_with_a_good_file_*`, `config_*`; nasłuch na 127.0.0.1 potwierdzony `netstat` |
| MCP-03 Kontrakt | PASS | `contract_*` |
| MCP-04 Autoryzacja | PASS | `security_*`, `token_*` |
| MCP-05 Spójny odczyt bez odpytywania | PASS | `data_of_one_read_come_from_one_scan`; liczba skanów w `05-BENCHMARK.md` |
| MCP-06 Świeżość i jakość | PASS | `data_*` |
| MCP-07 Audyt | PASS | `audit_*`, `security_log_*`; dziennik próbnej aplikacji |
| MCP-08 Pomiary | PASS | `05-BENCHMARK.md` |
| MCP-09 Zgodność | PASS dla 2 klientów i 2 wersji, reszta NOT RUN | `05-COMPATIBILITY.md` |
| MCP-10 Limity | PASS | `limits_*` |

## Macierz testów skilla

| ID | Wynik | ID | Wynik | ID | Wynik |
|---|---|---|---|---|---|
| P01 nowy protokół | PASS | S01 nieznana rola, wygaśnięcie | PASS | D01 stara wartość | PASS |
| P02 starszy protokół | PASS | S02 poza zakresem | PASS | D02 zła jakość | PASS |
| P03 lista i wywołanie | PASS | S03 paczka mieszana, strony | PASS | D03 restart, przerwany skan | PASS; zmiana zegara i uśpienie NOT RUN |
| P04 zły JSON | PASS | S04 rola w treści | PASS | D04 kodowanie wartości | PASS dla int16 i uint16; int32 jawnie nieobsługiwany |
| P05 struktura i tekst | PASS | S05 instrukcje w nazwach | PASS (dane bez wykonania) | D05 OPC UA | nie dotyczy |
| P06 limit czasu | PASS; anulowanie przez klienta NOT RUN | S06 wielkie żądania | PASS | D06 część z błędem | PASS |
| P07 stdio | nie dotyczy | S07 dowolny adres | PASS (nie ma takiego pola) | C01 brak zapisu | PASS |
| P08 HTTP | PASS bez TLS i OAuth (nie ma ich) | S08 sekrety | PASS | C02–C04 zmiany | nie dotyczy |
| R01 równoległość | PASS | S09 awaria audytu przy zmianie | nie dotyczy (brak zmian) | R03 zamknięcie | PASS |
| R02 powolny klient, seria | PASS | S10 cache | PASS | R04 awaria źródła | PASS (`data_is_unavailable_*`) |

## Kontrole końcowe

| Kontrola | Przed fazą | Po fazie |
|---|---|---|
| `cargo test --all-features` | 296/296 | 342/342, 1 pominięty (host benchmarku) |
| `cargo clippy --all-targets -D warnings` z cechami i bez | 0 (z cechami) | 0 i 0 |
| `cargo fmt --check` | 0 | 0 |
| `cargo audit --deny warnings` | nie mierzono (brak narzędzia) | 0 |
| `npm run build`, `test`, `check`, `npm audit` | 0; 473/473; 0/0; 0 | 0; 473/473; 0/0; 0 |

Testy Rust na tym Windows wymagały manifestu obok pliku testowego, także przed fazą. CI działa na Linuksie i nie było uruchamiane, bo nie było push.

## Ryzyka, które zostają
- Lokalny proces bez tokenu może zająć 32 połączenia i odciąć klientów MCP; skan działa dalej.
- Unieważnienie tokenu wymaga restartu aplikacji.
- Uprawnienie dotyczy id tagu; kto zmienia tagi w oknie, może wskazać pod nim inny adres.
- Wartości wpisane między skanami są widoczne od razu, każda osobno.
- Bariery pamięci dla ARM sprawdzono tylko przeglądem.
- Dowody surowe (wynik benchmarku, mutacje, odpowiedzi klientów) są w `05-evidence/`; wyniku `netstat` i logu próbnej aplikacji nie zachowano.
- `rmcp` wydaje nowe wersje co kilka dni i miał podatności w transporcie HTTP; aktualizację trzeba poprzedzić powtórzeniem testów `protocol_*`.

## Znalezione poza zakresem
- Na Windows cykl 10 ms daje ok. 60 skanów/s zamiast 100 (rozdzielczość zegara), także bez MCP.
- `cargo test` na Windows nie startuje bez manifestu `comctl32` v6.
