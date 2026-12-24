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
| **Full suite command** | `npm run build && npm run test && npm run check && cd src-tauri && cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |
| **Estimated runtime** | niezmierzone; zapisać przy BASE-01 |

---

## Sampling Rate

- **After every task commit:** quick run command oraz clippy
- **After every plan wave:** full suite command
- **Before `/gsd-verify-work`:** full suite zielony, `svelte-check` z `0 ERRORS 0 WARNINGS` w treści (sam kod wyjścia nie wystarcza)
- **Max feedback latency:** do ustalenia po BASE-01

---

## Per-Task Verification Map

Wiersze są na poziomie wymagań; identyfikatory zadań pochodzą z plików PLAN.md.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| — | — | — | BASE-01 | — | N/A | smoke | full suite, `cargo audit` osobno | ❌ zapis wyników | ⬜ pending |
| — | — | — | ERR-01 | — | błąd logiki przełącza silnik w FAULT z kodem 1, 2 lub 3 | integracja w module (wątek) | `cargo test --all-features faults_engine` (w `src-tauri/`) | ❌ W0 | ⬜ pending |
| — | — | — | ERR-02 | — | zły program lub adres nie powoduje paniki | fuzz i test tabelaryczny | `cargo test --all-features -- fuzz_scan out_of_range` | ⚠️ fuzz niepełny | ⬜ pending |
| — | — | — | ERR-03 | — | restart z FAULT wraca do RUN; przy pozostawionej przyczynie wraca do FAULT | integracja w module | `cargo test --all-features restart` | ❌ W0 | ⬜ pending |
| — | — | — | ERR-04 | — | błąd utworzenia wątku daje `Err` i STOP | jednostkowy | `cargo test --all-features spawn` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

Filtry nazw testów są propozycją; ostateczne nazwy ustalają plany.

---

## Wave 0 Requirements

- [ ] Trait `ScanEvents` i `start_with` w `src-tauri/src/plc/engine.rs` (po BASE-01): bez nich testów ERR-01, ERR-03, ERR-04 nie da się napisać
- [ ] Pomocniki testowe zdarzeń w `mod tests` w `engine.rs`
- [ ] Instalacja frameworka niepotrzebna (tylko `npm ci`)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Rozstrzygnięcie większych zastanych błędów | BASE-01 | decyzja użytkownika (D-02) | przejrzeć zapis wyników i wskazać, co naprawić w tej fazie |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency ustalony po BASE-01
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
