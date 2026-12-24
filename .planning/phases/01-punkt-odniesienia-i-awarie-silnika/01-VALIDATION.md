---
phase: "1"
slug: "punkt-odniesienia-i-awarie-silnika"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-24"
---

# Phase 1 — Validation Strategy

> Kontrakt walidacji dla próbkowania informacji zwrotnej w trakcie wykonania fazy.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | wbudowany `cargo test` (testy w modułach); Vitest 4.1.10 dla frontendu |
| **Config file** | `src-tauri/Cargo.toml`, `vitest.config.ts` |
| **Quick run command** | `cd src-tauri && cargo test --all-features plc::engine` |
| **Full suite command** | `npm run build && npm run test && npm run check -- --fail-on-warnings && cd src-tauri && cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |
| **Estimated runtime** | ok. 6 s (pełny zestaw, zmierzone 5,92 s po pierwszej kompilacji Rust) |

---

## Sampling Rate

- **After every task commit:** quick run command oraz clippy
- **After every plan wave:** full suite command
- **Before `/gsd-verify-work`:** full suite zielony, `svelte-check` z `0 ERRORS 0 WARNINGS` w treści (sam kod wyjścia nie wystarcza)
- **Max feedback latency:** ok. 3 s (quick run command i clippy: 2,52 s z rekompilacją crate, 0,41 s bez zmian w kodzie)

---

## Per-Task Verification Map

Task ID ma postać faza-plan-zadanie. Pełne komendy razem z warunkiem niepowodzenia są w blokach `<verify>` plików PLAN.md; tu jest skrót. Komendy `cargo` działają w `src-tauri/`. Filtr, który nie dopasuje żadnego testu, kończy się kodem 0, więc wynik trzeba sprawdzać po linii `... ok` z nazwą testu.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 01-01-01 | 01 | 1 | BASE-01 | T-01-01, T-01-SC | zapis wyników powstaje przed zmianą kodu, a instalacja używa tylko lockfile | smoke | sprawdzenie, że commit `01-BASELINE.md` nie różni się od `64820c2` w kodzie, oraz obecności sekcji, komend i kompletnych wierszy tabeli | ❌ `01-BASELINE.md` tworzy to zadanie | ⬜ pending |
| 01-01-02 | 01 | 1 | BASE-01 | T-01-01 | N/A | smoke | `npm run check -- --output machine --fail-on-warnings`, `npm run build && npm run test` | ✅ | ⬜ pending |
| 01-01-03 | 01 | 1 | BASE-01 | T-01-02 | znane podatności mają jawną decyzję użytkownika | decyzja użytkownika i sprawdzenie zapisu | linia `- Wybór:` w `01-BASELINE.md` | ❌ sekcję dopisuje to zadanie | ⬜ pending |
| 01-02-01 | 02 | 2 | ERR-01 | T-01-06, T-01-SC | dzielenie przez zero w działającym silniku daje FAULT z kodem 3 i zdarzenie dla UI | integracja w module (wątek) | `cargo test --lib --all-features divide_by_zero_faults_engine` | ❌ test tworzy to zadanie | ⬜ pending |
| 01-02-02 | 02 | 2 | ERR-04 | T-01-03, T-01-04, T-01-05 | błąd utworzenia wątku daje `Err` i STOP, a kolejny start działa | integracja w module, ręcznie w aplikacji | `cargo test --lib --all-features plc::engine` (testy `spawn_failure_*`, `start_while_running_*`) | ❌ testy tworzy to zadanie | ⬜ pending |
| 01-02-03 | 02 | 2 | ERR-01, ERR-03 | T-01-04, T-01-11 | kody 1 i 2 z komunikatem; restart z FAULT wraca do RUN także tuż po błędzie, przy pozostawionej przyczynie do FAULT, a bez RUN skan nie rusza | integracja w module (wątek), 20 powtórzeń | `cargo test --all-features` (testy `*_faults_engine`, `restart_*`, `start_right_after_fault_*`, `start_after_fault_*`, `fault_does_not_resume_by_itself`) | ❌ testy tworzy to zadanie | ⬜ pending |
| 01-03-01 | 03 | 3 | ERR-02 | T-01-07 | żaden z 18 rodzajów elementów LAD nie powoduje paniki | fuzz z asercjami pokrycia | `cargo test --lib --all-features fuzz_scan_never_panics` | ⚠️ fuzz istnieje, niepełny | ⬜ pending |
| 01-03-02 | 03 | 3 | ERR-02 | T-01-07, T-01-08 | adres spoza zakresu daje `ScanError::Memory`, a zepsuty bytecode nie powoduje paniki | test tabelaryczny i mutacje | `cargo test --lib --all-features plc::engine` (testy `out_of_range_address_is_memory_error`, `malformed_bytecode_scan_never_panics`) | ❌ testy tworzy to zadanie | ⬜ pending |
| 01-03-03 | 03 | 3 | ERR-02 | T-01-09, T-01-SC | clippy odrzuca `unwrap`, `expect` i indeksowanie w modułach ścieżki skanu | lint i pełny zestaw | `cargo clippy --all-targets --all-features -- -D warnings`, potem full suite | ❌ atrybuty dodaje to zadanie | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

Osobnej fali 0 nie ma, bo przed BASE-01 nie wolno zmienić kodu. Te elementy powstają w zadaniach, które ich potrzebują:

- [ ] Trait `ScanEvents` w `src-tauri/src/plc/engine.rs` (01-02-01) i `start_with` (01-02-02): bez nich testów ERR-01, ERR-03, ERR-04 nie da się napisać
- [ ] Pomocniki testowe zdarzeń w `mod tests` w `engine.rs` (01-02-01)
- [ ] Instalacja frameworka niepotrzebna (tylko `npm ci`, 01-01-01)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Rozstrzygnięcie większych zastanych błędów (01-01-03) | BASE-01 | decyzja użytkownika (D-02) | przejrzeć zapis wyników i wybrać `defer`, `insert-phase` albo `fix-first` |
| Zdarzenia `plc://*` docierają do okna aplikacji (01-02-02) | ERR-01, ERR-03 | testy używają atrapy, a testowy runtime Tauri jest wykluczony (D-04) | `npm run tauri:dev`: Math DIV z R1 = 0 i RUN pokazuje `Fault 3: divide by zero`; po zmianie na ADD i RUN błąd znika, a licznik skanów rośnie |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency ustalony po BASE-01
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
