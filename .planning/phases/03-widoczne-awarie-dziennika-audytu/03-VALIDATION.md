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
| **Estimated runtime** | szybka: kilka sekund po kompilacji; pełna: ok. 60 s |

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
| (uzupełnia planista po ustaleniu planów) | | | | | | | | | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

Testy powstają razem z kodem, w tym samym zadaniu. Osobnej fali na szkielety nie trzeba, bo oba frameworki działają.

- [ ] `src-tauri/src/audit.rs`: pomocnik z katalogiem tymczasowym i wstrzykiwanie błędów zapisu tylko w `#[cfg(test)]`
- [ ] `src/shared/lib/auditText.test.ts`
- [ ] `src/shared/stores/plc.audit.test.ts` (fake timers)
- [ ] `src/features/audit/AuditBanner.test.ts`, `src/features/audit/AuditPanel.test.ts`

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
