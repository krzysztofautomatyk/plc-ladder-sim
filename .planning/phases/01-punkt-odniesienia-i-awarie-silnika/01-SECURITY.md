---
phase: "1"
slug: "punkt-odniesienia-i-awarie-silnika"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-24"
---

# Faza 1: bezpieczeństwo

Rejestr pochodzi z bloków `<threat_model>` w trzech planach fazy (powstał w czasie planowania). Sprawdzenie ma poziom ASVS 1: obecność każdej mitygacji w kodzie na `38595ed` i przebieg wskazanych testów. Nowych zagrożeń nie szukano.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| rejestry npm i crates.io → środowisko deweloperskie | `npm ci` i `cargo` pobierają kod osób trzecich | pakiety przypięte w lockfile |
| wyniki kontroli → decyzje w kolejnych planach | błędny punkt odniesienia ukryłby regresję | wyniki komend |
| program użytkownika → wątek skanu | dane i adresy z programu LAD decydują o błędzie skanu | JSON i bytecode programu |
| silnik → UI i klient Modbus | stan RUN, STOP lub FAULT jest podstawą decyzji użytkownika | stan silnika, obraz procesu |
| klient Modbus i UI → obraz procesu | wartości operandów mogą być dowolne | rejestry i bity |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation (dowód) | Status |
|-----------|----------|-----------|----------|-------------|--------------------|--------|
| T-01-01 | Repudiation | `01-BASELINE.md` | medium | mitigate | commit `9f4fb14` poprzedza `698917a`; względem `64820c2` zmienia poza `.planning/` tylko `.claude/CLAUDE.md` | closed |
| T-01-02 | Elevation of Privilege | podatne zależności | high | mitigate | decyzja użytkownika zapisana w `01-BASELINE.md` (`Wybór: insert-phase`); faza 01.1 wykonana (`fe97b34`, `c5fea4f`) | closed |
| T-01-03 | Denial of Service | `PlcEngine::start_with` | medium | mitigate | po błędzie `spawn` stan STOP i `running = false`; testy `spawn_failure_*` przechodzą | closed |
| T-01-04 | Spoofing | `running` i `run_state` przy restarcie | medium | mitigate | `finish_scan_thread` zwalnia `running` na końcu; test `exiting_thread_does_not_overwrite_run_of_the_next_start` | closed |
| T-01-05 | Repudiation | nieudany start | low | mitigate | `error!` w `start_with`, wpis `START_SIMULATION_FAILED` w `commands.rs` | closed |
| T-01-06 | Tampering | trait `ScanEvents` | low | accept | R-01; `src-tauri/capabilities/` i `tauri.conf.json` bez zmian od `64820c2` | closed |
| T-01-07 | Denial of Service | `execute_scan`, błędny adres lub operand | high | mitigate | testy `fuzz_scan_never_panics` i `out_of_range_address_is_memory_error` przechodzą | closed |
| T-01-08 | Denial of Service | `execute_scan`, zepsuty bytecode | high | mitigate | test `malformed_bytecode_scan_never_panics` przechodzi | closed |
| T-01-09 | Denial of Service | przyszłe `unwrap`, `expect`, indeksowanie | medium | mitigate | `#![deny(...)]` w `engine.rs`, `memory.rs`, `compiler.rs`; `cargo clippy -D warnings` kod 0 | closed |
| T-01-10 | Denial of Service | bardzo duży program | low | accept | R-02; przekroczenie cyklu trafia do logu (`scan cycle overrun`) | closed |
| T-01-11 | Denial of Service | czekanie po FAULT w głównym wątku | low | mitigate | `FAULT_EXIT_LIMIT` = 500 ms; test `start_after_fault_is_rejected_when_thread_hangs` | closed |
| T-01-SC | Tampering | instalacje npm i cargo | high | mitigate | od `64820c2` do ostatniego commita planu 01-03 (`060b006`) brak zmian w `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json` | closed |

*Severity: critical > high > medium > low. Do `threats_open` liczą się tylko otwarte zagrożenia od poziomu `high`.*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-01 | T-01-06 | trait działa tylko w procesie aplikacji i nie dodaje komend IPC ani uprawnień Tauri | plan 01-02; potwierdzone zbiorczo przez użytkownika w czacie | 2026-12-24 |
| R-02 | T-01-10 | poza ERR-02; plik otwiera lokalny użytkownik | plan 01-03; potwierdzone zbiorczo przez użytkownika w czacie | 2026-12-24 |

---

## Poza zakresem tego sprawdzenia

Po planach fazy 1 doszły deweloperski serwer MCP (`src-tauri/src/dev_mcp.rs`, feature `dev-mcp`) i zmiany serwera Modbus. Nie należą do rejestru tej fazy i nie były tu oceniane.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-24 | 12 | 12 | 0 | Claude (orkiestrator, sprawdzenie L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** mitygacje sprawdził agent 2026-12-24; ryzyka R-01 i R-02 potwierdził użytkownik
