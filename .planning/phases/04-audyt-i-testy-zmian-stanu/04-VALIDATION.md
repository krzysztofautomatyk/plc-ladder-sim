---
phase: "4"
slug: "audyt-i-testy-zmian-stanu"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-25"
---

# Phase 4 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Source: `04-RESEARCH.md`, "Validation Architecture".

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust test harness (cargo test) z `tauri::test` w `[dev-dependencies]`; Vitest 4 (środowisko `node`, SSR dla komponentów) |
| **Config file** | `vitest.config.ts`; testy Rust w modułach `#[cfg(test)]` |
| **Quick run command** | `cargo test --manifest-path src-tauri/Cargo.toml --all-features -- <moduł>` / `npx vitest run <plik>` |
| **Full suite command** | `npm run build && npm run test && npm run check`, potem w `src-tauri/`: `cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |
| **Estimated runtime** | szybka: 2-4 s po kompilacji; pełna: ok. 10 s przy skompilowanych zależnościach, pierwsza kompilacja testów ok. 45 s. Zmierzone na `33af76d` przy skompilowanym kodzie: frontend 4 s, Rust 3 s, razem 7 s |

Vitest i kompilacja cargo nie mogą działać równocześnie: pod obciążeniem testy z zegarem padają bez powodu. Zawężone uruchomienie musi pokazać co najmniej jeden test, bo cargo z pustym filtrem kończy się kodem 0.

---

## Sampling Rate

- **After every task commit:** szybkie polecenie dla dotkniętego modułu
- **After every plan wave:** pełny zestaw
- **Before `/gsd-verify-work`:** pełny zestaw zielony
- **Max feedback latency:** 60 s

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 04-01-01 | 04-01 | 1 | AUDIT-04, TEST-01, TEST-02, TEST-03 | T-04-01, T-04-04, T-04-SC | Wymuszenie Q, R, M i MR zostawia wpis z autorem i wartością; odmowa nic nie zmienia; cecha `test` nie trafia do wydania | unit (Rust, SSR) | `cargo test --lib --all-features commands::` z listą nazw; `npx vitest run src/features/audit/AuditPanel.test.ts`; `CECHA-OK` | ❌ `commands/tests.rs` powstaje w zadaniu | ✅ green |
| 04-01-02 | 04-01 | 1 | AUDIT-04, TEST-01, TEST-02, TEST-03 | T-04-02, T-04-03 | Zmiana tagów i wyczyszczenie logów mają ślad; długość wpisu nie zależy od danych z okna | unit (Rust) | `cargo test --lib --all-features` z listą nazw (`plc::symbols::`, `commands::`) | ❌ testy powstają w zadaniu | ✅ green |
| 04-02-01 | 04-02 | 2 | AUDIT-05, TEST-01, TEST-03 | T-04-05, T-04-06, T-04-08 | Pierwszy zapis z sieci ma wpis od razu, następne są liczbą wspólną dla serwera; odczyty bez wpisu | unit i gniazdo (Rust) | `cargo test --lib --all-features` z listą nazw (`plc::write_log::`, `plc::modbus::`, `commands::`); `ASERCJE-OK` | ❌ `write_log.rs` powstaje w zadaniu | ✅ green |
| 04-02-02 | 04-02 | 2 | AUDIT-05 | T-04-05, T-04-06, T-04-08, T-04-10 | Każdy powód odmowy ma osobną serię; kody wyjątków i ochrona adresów bez zmian | unit i gniazdo (Rust) | `cargo test --lib --all-features plc::` z listą nazw; `ASERCJE-OK` | ❌ testy powstają w zadaniu | ✅ green |
| 04-02-03 | 04-02 | 2 | AUDIT-05, TEST-01, TEST-03 | T-04-07, T-04-09 | Liczba co 60 s, przed przełączeniem zgody i przy zamknięciu; zamknięcie nie czeka na zmianę portu | unit i gniazdo (Rust) | `cargo test --lib --all-features` z listą nazw (`plc::modbus::`, `commands::`); `WYJSCIE-OK` | ❌ testy powstają w zadaniu | ✅ green |
| 04-03-01 | 04-03 | 3 | TEST-01, TEST-02, TEST-03 | T-04-11, T-04-12 | Nieprzypisana komenda psuje test; błędny program nie zmienia stanu | unit (Rust) | `cargo test --lib --all-features commands::` z listą nazw | ✅ po 04-01 | ✅ green |
| 04-03-02 | 04-03 | 3 | TEST-01, TEST-02, TEST-03 | T-04-12 | 23 komendy z testem stanu i wpisu, 15 z testem odmowy; testy bez prawdziwego dziennika i stałych portów | unit (Rust) | `KOMENDY-TESTY-OK`; `POWTORZENIA-OK` | ✅ po 04-01 | ✅ green |
| 04-04-01 | 04-04 | 4 | AUDIT-04, AUDIT-05 | T-04-15 | Dokumentacja mówi, czego dziennik nie widzi i co ginie przy zabiciu procesu | kontrola tekstu + przegląd | `DOCS-OK`; `KOMENDY-OK` | ❌ sekcje powstają w zadaniu | ✅ green |
| 04-04-02 | 04-04 | 4 | AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03 | T-04-16, T-04-SC | Zależności wydania, uprawnienia Tauri, CSP, silnik i format dziennika bez zmian | pełny zestaw | pełny zestaw z "Full suite command"; `KOMENDY-TESTY-OK`; `GRANICE-OK`; `CECHA-OK` | ✅ | ✅ green |
| 04-04-03 | 04-04 | 4 | AUDIT-04, AUDIT-05 | T-04-13, T-04-14, T-04-17 | Próba nie dotyka dziennika, portów ani procesu użytkownika; token poza repozytorium | prawdziwe okno (dev MCP) i klient Modbus, werdykty ze skryptu | `SMOKE-LOG-OK`; `SMOKE-PASS` (`04-04-window-trial.jsonl` i tabela w SUMMARY) | ❌ skrypt, wyniki i tabela powstają w zadaniu | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `src-tauri/Cargo.toml` — `tauri` z cechą `test` w `[dev-dependencies]`, `Cargo.lock` bez zmian
- [x] `src-tauri/src/commands.rs` — `State` w `clear_logs` (04-01), `start_simulation` generyczne po `Runtime` (04-03)
- [x] `src-tauri/src/commands/tests.rs` — aplikacja testowa z prawdziwym `AppState`, testy 23 komend, strażnik listy komend (TEST-01, TEST-02, TEST-03, AUDIT-04)
- [x] `src-tauri/src/plc/write_log.rs` — maszyna stanów licznika z testami bez czekania (AUDIT-05)
- [x] `src-tauri/src/logbuf.rs` — wstawianie linii testowej do globalnego bufora

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Wiersze tabeli Audit trail z autorem i układ przy 1024x700 | AUDIT-04 | testy komponentów renderują bez `onMount`, więc nie widzą wierszy | osobna kopia aplikacji, własny `HOME`: wymuszenie Q/M/R/MR, zmiana tagów, czyszczenie logów, odczyt tabeli |
| Licznik zapisów w prawdziwej aplikacji i przy jej zamknięciu | AUDIT-05 | `RunEvent::Exit` działa tylko w prawdziwej pętli zdarzeń | ta sama kopia, Modbus na porcie 5031 i 5033, dev MCP na 5032, klient Modbus: seria zapisów, odmowa, zatrzymanie serwera, zamknięcie aplikacji, odczyt pliku dziennika kopii |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** sprawdził agent 2026-12-25 na `67cee5b`: 284 testy Rust, 466 Vitest, próba w oknie powtórzona po poprawce z przeglądu
