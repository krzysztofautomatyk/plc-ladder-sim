---
phase: "3"
slug: "widoczne-awarie-dziennika-audytu"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-25"
---

# Phase 3 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Source: `03-RESEARCH.md`, "Validation Architecture".

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust test harness (cargo test) i Vitest 4 (środowisko `node`, SSR dla komponentów) |
| **Config file** | `vitest.config.ts`; testy Rust w modułach `#[cfg(test)]` |
| **Quick run command** | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit` / `npx vitest run <plik>` |
| **Full suite command** | `npm run build && npm run test && npm run check`, potem w `src-tauri/`: `cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |
| **Estimated runtime** | szybka: kilka sekund po kompilacji; pełna: 8 s zmierzone na `07d0d0c` przy skompilowanych zależnościach (build 1 s, Vitest 2 s, check 2 s, fmt 0 s, clippy 1 s, cargo test 2 s) |

Vitest i kompilacja cargo nie mogą działać równocześnie: pod obciążeniem testy z zegarem padają bez powodu.

---

## Sampling Rate

- **After every task commit:** szybka komenda dla dotkniętej warstwy
- **After every plan wave:** pełny zestaw
- **Before `/gsd-verify-work`:** pełny zestaw zielony
- **Max feedback latency:** 60 s

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 03-01-01 | 03-01 | 1 | AUDIT-01 | T-03-01 | Nieudany zapis nie gubi wpisu po cichu; ścieżka i błąd trafiają do okna jako tekst | unit (Rust, Vitest, SSR) | `cargo test --lib --all-features audit::` z listą nazw; `npx vitest run src/features/audit/AuditBanner.test.ts src/shared/stores/plc.audit.test.ts src/shared/lib/auditText.test.ts src/shared/lib/api.test.ts` | ❌ powstaje w zadaniu (jest tylko `api.test.ts`) | ✅ green |
| 03-01-02 | 03-01 | 1 | AUDIT-01, AUDIT-02 | T-03-02, T-03-03, T-03-04 | Aplikacja nie rusza treści, której nie zapisała, także przy sprzątaniu po nieudanym zapisie; plik nie wywołuje paniki; logi bez powtórek | unit (Rust) | `cargo test --lib --all-features audit::` z listą nazw; kontrola lintu modułu | ❌ powstaje w zadaniu | ✅ green |
| 03-02-01 | 03-02 | 2 | AUDIT-01, AUDIT-02 | T-03-12 | Brak katalogu danych nie zatrzymuje startu i jest widoczny w stanie | unit (Rust) | `cargo test --lib --all-features audit::` z listą nazw | ❌ powstaje w zadaniu | ✅ green |
| 03-02-02 | 03-02 | 2 | AUDIT-02, AUDIT-03 | T-03-08, T-03-09, T-03-11 | Uszkodzony lub nieczytelny plik nie przechodzi sprawdzenia; format hasha bez zmian | unit (Rust) | `cargo test --lib --all-features audit::` z listą nazw; `OPISY-OK`; `HASH-OK` | ❌ powstaje w zadaniu | ✅ green |
| 03-03-01 | 03-03 | 3 | AUDIT-01, AUDIT-02, AUDIT-03 | T-03-16 | Ukryty pasek wraca przy nowej awarii | unit (Vitest, SSR) | `npx vitest run src/shared/lib/auditText.test.ts src/shared/stores/plc.audit.test.ts src/features/audit/AuditBanner.test.ts` | ✅ po 03-01 | ✅ green |
| 03-03-02 | 03-03 | 3 | AUDIT-01, AUDIT-02, AUDIT-03 | T-03-13, T-03-14, T-03-15 | Zielony wynik tylko przy znanym stanie bez problemu; bez `{@html}`; jedno zapytanie naraz | unit (Vitest, SSR) | `npx vitest run src/shared/lib/auditText.test.ts src/shared/stores/plc.audit.test.ts src/features/audit/AuditPanel.test.ts src/features/audit/AuditBanner.test.ts`; `WIDOK-OK` | ❌ `AuditPanel.test.ts` powstaje w zadaniu | ✅ green |
| 03-04-01 | 03-04 | 4 | AUDIT-06 | T-03-19 | Dokumentacja nie obiecuje więcej, niż łańcuch wykrywa | kontrola tekstu + przegląd | `DOCS-OK`; `OBIETNICE-OK`; `KOMENDY-OK` | ❌ sekcja powstaje w zadaniu | ✅ green |
| 03-04-02 | 03-04 | 4 | AUDIT-01, AUDIT-02, AUDIT-03 | T-03-20, T-03-SC | Zależności, uprawnienia Tauri, CSP, silnik i Modbus bez zmian | pełny zestaw | pełny zestaw z "Full suite command"; `GRANICE-OK` | ✅ | ✅ green |
| 03-04-03 | 03-04 | 4 | AUDIT-01, AUDIT-02, AUDIT-03 | T-03-17, T-03-18 | Test nie dotyka dziennika użytkownika; token poza repozytorium | prawdziwe okno (dev MCP), werdykty ze skryptu | `SMOKE-LOG-OK`; `SMOKE-PASS` (`smoke-home-03/results.jsonl` i tabela w SUMMARY) | ❌ wyniki i tabela powstają w zadaniu | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

Testy powstają razem z kodem, w tym samym zadaniu. Osobnej fali na szkielety nie trzeba, bo oba frameworki działają.

- [x] `src-tauri/src/audit.rs`: pomocnik z katalogiem tymczasowym i wstrzykiwanie błędów zapisu tylko w `#[cfg(test)]`
- [x] `src/shared/lib/auditText.test.ts`
- [x] `src/shared/stores/plc.audit.test.ts` (fake timers)
- [x] `src/features/audit/AuditBanner.test.ts`, `src/features/audit/AuditPanel.test.ts`

---

## Manual-Only Verifications

Tylko z innym identyfikatorem aplikacji. Prawdziwego dziennika użytkownika (`com.plc-ladder-sim.pro`) nie wolno otwierać do zapisu, przenosić ani psuć.

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Pasek D razem z paskiem FAULT i długą ścieżką mieści się w 1024x700 | AUDIT-03, D-15 | Układ w prawdziwym WebView | Uszkodzony plik w osobnym katalogu danych, FAULT, okno 1024x700 |
| Plik przeniesiony w trakcie RUN, potem odłożony | AUDIT-01, D-20, D-21 | Prawdziwe okno, skan i system plików | `mv`, operacja, pasek w ciągu 1 s, operacja udana, `Scan` rośnie; `mv` z powrotem, operacja, pasek znika |
| Katalog w miejscu pliku przed startem | AUDIT-02 | Ścieżka `setup` w Tauri nie jest testowalna jednostkowo | Pasek U, nic nie zapisane |
| `Hide`: fokus, powrót przy nowym rodzaju awarii | D-13 | Fokus w prawdziwym oknie | Klawiatura i mysz |
| Widok Logs bez powtórek przez 30 s przy otwartym Audit trail | D-16 | Odpytywanie z prawdziwego okna | Uszkodzony plik, licznik wpisów w logach |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
