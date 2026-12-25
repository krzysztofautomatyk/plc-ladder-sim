---
phase: "2"
slug: "zerowanie-q-przy-fault-i-stop"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Faza 2: bezpieczeństwo

Rejestr pochodzi z bloków `<threat_model>` w czterech planach fazy. Sprawdzenie ma poziom ASVS 1: obecność każdej mitygacji w kodzie na `f3c13dc` i przebieg wskazanych testów. Zagrożenia T-02-I1 do T-02-I3 dopisano po integracji, bo szybkie zadania 261225-2q7 i 261225-5sq dodały komendy i narzędzia, których plany fazy nie znały.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| klient Modbus → obraz procesu | zapis z sieci do cewek i rejestrów; serwer słucha na 127.0.0.1 | FC05, FC06, FC15, FC16 |
| okno (webview) → komendy Tauri | klik bitu Q, wczytanie programu, zgłoszenie niezapisanych edycji | argumenty komend |
| backend → okno | zdarzenia i odpowiedzi komend, bez gwarancji kolejności | stan silnika, obraz procesu |
| wątek skanu ↔ główny wątek | przejście stanu i wyjścia Q | flagi, pamięć PLC |
| plik programu (JSON, bytecode) → kompilator i okno | plik może pochodzić od innej osoby | program LAD |
| klient lokalny → deweloperski serwer MCP | kto ma token, może wszystko, co interfejs | polecenia, logi, stan |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation (dowód) | Status |
|-----------|----------|-----------|----------|-------------|--------------------|--------|
| T-02-01 | Tampering | Q przy wyścigu STOP lub FAULT ze skanem | high | mitigate | `scan_gate`; testy `stop_during_scan_clears_outputs`, `stop_before_scan_takes_the_gate_writes_no_output` przechodzą | closed |
| T-02-02 | Denial of Service | okno czekające na wątek skanu | medium | mitigate | `THREAD_EXIT_LIMIT` = 500 ms; test `start_after_stop_is_rejected_when_thread_hangs` | closed |
| T-02-03 | Tampering | klient Modbus załącza Q zaraz po STOP | medium | accept | R-01 | closed |
| T-02-04 | Repudiation | nieudana budowa runtime bez zdarzenia | medium | mitigate | test `runtime_build_failure_faults_and_clears_outputs` | closed |
| T-02-05 | Elevation of Privilege | zapis Q z okna | low | accept | R-02; `src-tauri/capabilities/` bez zmian od `f010e1b` | closed |
| T-02-06 | Spoofing | okno pokazuje RUN lub stare Q przy zatrzymanym silniku | high | mitigate | testy kolejności w `plc.runState.test.ts`; test na żywo RUN, STOP i FAULT | closed |
| T-02-07 | Tampering | RUN uruchamia inny program niż widoczny | high | mitigate | `plc.loadFallback.test.ts`, `plc.runState.test.ts` | closed |
| T-02-08 | Denial of Service | odświeżanie zalewa główny wątek | low | mitigate | `IDLE_REFRESH_MS` = 500, `refreshInFlight`; testy odświeżania w `plc.runState.test.ts` | closed |
| T-02-09 | Tampering | treść błędu z programu w pasku | low | accept | R-03; w `src/` nie ma `{@html}` | closed |
| T-02-10 | Tampering | program po cichu nadpisuje słowo albo dzieli stan bloków | high | mitigate | testy `word_operand_*`, `duplicate_*_instance_is_rejected` | closed |
| T-02-11 | Denial of Service | panika kompilatora | high | mitigate | `#![deny(...)]` w `compiler.rs`, `engine.rs`, `memory.rs`; testy `fuzz_*`, `malformed_bytecode_scan_never_panics` | closed |
| T-02-12 | Repudiation | fuzz, który przestaje coś sprawdzać | medium | mitigate | asercje pokrycia w `fuzz_scan_never_panics` i `fuzz_random_programs_never_panic_and_roundtrip` | closed |
| T-02-13 | Elevation of Privilege | osłabienie domyślnych zabezpieczeń | high | mitigate | `git diff f010e1b f3c13dc` jest pusty dla uprawnień, `tauri.conf.json`, mapy Water Tank i `modbus_map.rs`; na żywo: serwer wyłączony po starcie, zapis odrzucony wyjątkiem 04, chronione Q wyjątkiem 02 | closed |
| T-02-14 | Repudiation | dokumentacja obiecuje więcej niż kod | medium | mitigate | UAT 10; opis resetu bloków poprawiony razem z kodem w `a05fc7b` | closed |
| T-02-15 | Tampering | zapis Modbus włączony podczas testu | medium | mitigate | testy na 127.0.0.1, w osobnym katalogu danych; aplikacja testowa zamknięta | closed |
| T-02-16 | Information Disclosure | `PLC_MCP_TOKEN` | medium | mitigate | `02-04-SUMMARY.md`; tokenu nie ma w repozytorium | closed |
| T-02-17 | Tampering | dziennik audytu użytkownika | medium | mitigate | osobny `HOME` (02-04) lub osobny identyfikator aplikacji `com.plc-ladder-sim.verify` | closed |
| T-02-SC | Tampering | instalacje npm i cargo | high | mitigate | `package*.json`, `Cargo.toml` i `Cargo.lock` bez zmian od `f010e1b`; `npm audit` i `cargo audit` bez podatności | closed |
| T-02-I1 | Denial of Service | pytanie przy zamykaniu blokuje wyjście z aplikacji | medium | mitigate | gdy okno nie odpowiada, kolejne żądanie po 5 s zamyka aplikację; testy w `close_guard.rs` i próba na żywo | closed |
| T-02-I2 | Elevation of Privilege | nowe narzędzia MCP (`window`, `menu`, `logs`, `plc_state`) | medium | mitigate | te same bramki co `ui_eval`: feature `dev-mcp` i `debug_assertions`, 127.0.0.1, token od 32 znaków, kontrola Host i Origin; potwierdził przegląd kodu | closed |
| T-02-I3 | Tampering | nowa komenda `check_program` | low | mitigate | tylko kompiluje, nie zmienia programu ani silnika; potwierdził przegląd kodu | closed |

*Severity: critical > high > medium > low. Do `threats_open` liczą się tylko otwarte zagrożenia od poziomu `high`.*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-01 | T-02-03 | decyzje D-02 i D-03: zapis jest domyślnie wyłączony, a mapa Water Tank chroni Q; opis w `docs/MODBUS.md` | plan 02-01 | 2026-12-24 |
| R-02 | T-02-05 | komenda `set_coil` istniała wcześniej | plan 02-01 | 2026-12-24 |
| R-03 | T-02-09 | Svelte wypisuje komunikat jako tekst, CSP bez zmian | plan 02-02 | 2026-12-24 |

Użytkownik nie potwierdzał tych trzech ryzyk osobno.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-25 | 21 | 21 | 0 | Claude (orkiestrator, sprawdzenie L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** mitygacje sprawdził agent 2026-12-25; przyjęte ryzyka pochodzą z planów i czekają na uwagi użytkownika, jeśli jakieś ma
