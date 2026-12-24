# Phase 1: Punkt odniesienia i awarie silnika - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-24
**Phase:** 1-Punkt odniesienia i awarie silnika
**Areas discussed:** Punkt odniesienia, Testowalność silnika, Wyjście z FAULT, Dowód braku paniki

---

## Punkt odniesienia

| Option | Description | Selected |
|--------|-------------|----------|
| Drobne napraw | Drobiazgi od razu, większe spisać i zapytać | ✓ |
| Napraw wszystko | Nic nie rusza, dopóki nie jest zielono | |
| Tylko spisz | Lista błędów, faza idzie dalej | |

| Option | Description | Selected |
|--------|-------------|----------|
| Tylko audit | `cargo audit` spisany informacyjnie, pokrycie w CI | ✓ |
| Oba | Także instalacja `cargo-llvm-cov` | |
| Żaden | Tylko sześć kontroli z `AGENTS.md` | |

## Testowalność silnika

| Option | Description | Selected |
|--------|-------------|----------|
| Wydziel zdarzenia | Własny interfejs zdarzeń i atrapa w testach | ✓ |
| Atrapa Tauri | Testowy runtime Tauri, silnik generyczny | |

## Wyjście z FAULT

| Option | Description | Selected |
|--------|-------------|----------|
| RUN kasuje błąd | Obecne zachowanie, zabezpieczone testem | ✓ |
| Najpierw Reset I/O | RUN odrzucany do czasu resetu | |

## Dowód braku paniki

| Option | Description | Selected |
|--------|-------------|----------|
| Fuzz i linty | Wszystkie elementy LAD i zakaz w clippy | ✓ |
| Tylko fuzz | Bez nowych reguł | |
| Dodać proptest | Nowa zależność testowa | |

## Claude's Discretion

Kształt interfejsu zdarzeń, lista modułów pod lintami, sposób uruchamiania pętli w testach.

## Deferred Ideas

None
