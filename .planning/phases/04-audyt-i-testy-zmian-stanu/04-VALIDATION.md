---
phase: "4"
slug: "audyt-i-testy-zmian-stanu"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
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
| **Estimated runtime** | szybka: 2-4 s po kompilacji; pełna: ok. 10 s przy skompilowanych zależnościach, pierwsza kompilacja testów ok. 45 s |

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
| (uzupełniane z planów) | | | | | | | | | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `src-tauri/Cargo.toml` — `tauri` z cechą `test` w `[dev-dependencies]`, `Cargo.lock` bez zmian
- [ ] `src-tauri/src/commands.rs` — `start_simulation` generyczne po `Runtime`, `State` w `clear_logs`
- [ ] `src-tauri/src/commands/tests.rs` — aplikacja testowa z prawdziwym `AppState`, testy 23 komend, strażnik listy komend (TEST-01, TEST-02, TEST-03, AUDIT-04)
- [ ] `src-tauri/src/plc/write_log.rs` — maszyna stanów licznika z testami bez czekania (AUDIT-05)
- [ ] `src-tauri/src/logbuf.rs` — wstawianie linii testowej do globalnego bufora

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Wiersze tabeli Audit trail z autorem i układ przy 1024x700 | AUDIT-04 | testy komponentów renderują bez `onMount`, więc nie widzą wierszy | osobna kopia aplikacji, własny `HOME`: wymuszenie Q/M/R/MR, zmiana tagów, czyszczenie logów, odczyt tabeli |
| Licznik zapisów w prawdziwej aplikacji i przy jej zamknięciu | AUDIT-05 | `RunEvent::Exit` działa tylko w prawdziwej pętli zdarzeń | ta sama kopia, port 5031, klient Modbus: seria zapisów, odmowa, zatrzymanie serwera, zamknięcie aplikacji, odczyt pliku dziennika kopii |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
