---
phase: "2"
slug: "zerowanie-q-przy-fault-i-stop"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-24"
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust test harness (131 testów na starcie fazy); Vitest 4.1.12, środowisko `node` (179 testów po `ba9814e`) |
| **Config file** | `vitest.config.ts`; testy Rust w modułach `#[cfg(test)]` |
| **Quick run command** | `cargo test --manifest-path src-tauri/Cargo.toml --lib plc::engine` / `npx vitest run <plik>` |
| **Full suite command** | `npm run build && npm run test && npm run check && (cd src-tauri && cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features)` |
| **Estimated runtime** | zmierzone 2026-12-24 na `766ac99`: pełny zestaw 6 s przy rozgrzanym cache (kompilacja przyrostowa; czasu budowania od zera nie mierzono) |

---

## Sampling Rate

- **After every task commit:** szybka komenda dla dotkniętej warstwy
- **After every plan wave:** pełne testy Rust i Vitest oraz `npm run check` (0/0)
- **Before `/gsd-verify-work`:** pełny zestaw z definicji ukończenia zielony
- **Max feedback latency:** 120 seconds

---

## Per-Requirement Verification Map

| Requirement | Behavior | Test Type | Automated Command | File Exists | Status |
|-------------|----------|-----------|-------------------|-------------|--------|
| SAFE-01 | Po FAULT wszystkie cewki 0 (także `coil_set` i poza programem), FC01 też 0; M, R, MR bez zmian | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib fault` | ❌ W0 | ✅ green |
| SAFE-02 | STOP w środku skanu; spóźnione przejście nie kasuje wymuszenia | unit (wątki) | `cargo test --manifest-path src-tauri/Cargo.toml --lib stop` | ❌ W0 | ✅ green |
| SAFE-03 (silnik) | `set_coil` po STOP trwa przez drugi STOP i przez RUN | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib forced` | ❌ W0 | ✅ green |
| SAFE-03 (Modbus) | Mapa z zapisem Q i zapis włączony: FC05 ustawia Q; zapis wyłączony: 0x04; Water Tank: 0x02 | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib modbus` | częściowo | ✅ green |
| SAFE-03 (okno) | Klik Q działa przy STOP/FAULT, w RUN brak przycisków | unit | `npx vitest run src/shared/stores src/features/memory` | ❌ W0 | ✅ green |
| SAFE-04 | Dokumentacja opisuje Q przy FAULT/STOP | manual | przegląd | — | ✅ green |
| SAFE-05 | `stop()` i natychmiast `start()` przy przytrzymanym wątku | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib after_stop` | ❌ W0 | ✅ green |
| SAFE-06 | Zaraz po `stop()` `is_running()` jest fałszem; końcowy tick STOP i `memory` | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib after_stop` | ❌ W0 | ⬜ pending |
| SAFE-07 | Błąd budowy runtime: tick 100, `memory`, `fault`, Q = 0 | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib runtime` | ❌ W0 | ✅ green |
| SAFE-08 | `memory` po FAULT ma zerowe cewki; okno odświeża obraz tylko poza RUN | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib fault`; `npx vitest run src/shared/stores` | ❌ W0 | ⬜ pending |
| SAFE-09 | Błąd `updateProgram`: `api.start` nie wołane, komunikat zostaje | unit | `npx vitest run src/shared/stores` | ❌ W0 | ✅ green |
| EXEC-01 | Bit w operandzie słownym daje błąd z id elementu, także w gałęzi | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib word_operand` | ❌ W0 | ✅ green |
| EXEC-02 | Powtórzony numer T albo C: błąd; wolny numer z palety; Demo i Water Tank się kompilują | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib instance`; `npx vitest run instanceNumbers` | ❌ W0 | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `src-tauri/src/plc/engine.rs` (tests) — atrapa zapisująca `MemorySnapshot` w `Ev::Memory` i atrapa wstrzymująca wątek w `scan_tick`
- [x] `src/features/ladder/lib/instanceNumbers.test.ts` — EXEC-02
- [x] `src/shared/stores/plc.runState.test.ts` — STOP, RUN, odświeżanie (SAFE-08, SAFE-09)
- [x] `src/features/memory/MemoryView.test.ts` — render SSR (`svelte/server`), SAFE-03

Instalacja frameworka nie jest potrzebna.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Klik Q w Memory oraz RUN/STOP w prawdziwym oknie | SAFE-03, SAFE-06 | Środowisko `node` nie klika komponentów | `npm run tauri:dev`, STOP, klik Q, RUN, STOP |
| Q zapisane przez klienta Modbus przy STOP widoczne w oknie | SAFE-08 | Wymaga prawdziwego okna i klienta | Zmienić regułę Q na zapisywalną, włączyć zapis, FC05, obserwować Memory |
| Status po STOP i po błędzie w pierwszym skanie nie wraca do „running” | SAFE-06 | Kolejność zdarzeń w WebView to założenie z researchu (A1) | STOP i start programu z dzieleniem przez zero |
| Komunikat błędu kompilacji w pasku po RUN | SAFE-09 | Wygląd okna | Pusty network i RUN |
| Odrzucony import zostawia poprzedni program, a przycisk Demo ładuje program (`ba9814e`, dotąd niesprawdzone w Tauri) | SAFE-09, EXEC-02 | Testy store używają atrapy `api` | Test dymny 02-04, krok 5. Gałąź odrzuconego Demo jest nieosiągalna w oknie i ma tylko `plc.loadFallback.test.ts` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
