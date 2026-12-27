# Phase 5: Research

**Data:** 2026-12-27. Metoda: indeks crates.io, źródło pobranego `rmcp` 3.17.0, OSV, `cargo tree` na kopii projektu. Pewność: HIGH, o ile nie napisano inaczej.

## rmcp

| Cecha | Ustalenie |
|---|---|
| Wersja | 3.17.0 z 2026-12-22, najnowsza stabilna, nieusunięta |
| MSRV | 1.88, równa MSRV projektu |
| Licencja | Apache-2.0 |
| Protokoły | 2024-11-05, 2025-03-26, 2025-06-18, 2025-11-25, 2026-07-28 |
| `build.rs` | ustawia `core.hooksPath` tylko, gdy dwa katalogi wyżej są `.githooks` i `.git`, czyli w repozytorium SDK; w rejestrze cargo nic nie robi |

Podatności w OSV: GHSA-89vp-x53w-74fx (naprawa 1.4.0), GHSA-33f5-2c5q-wgwj, GHSA-9pj6-vhgr-3mwh, GHSA-c9xm-49cp-xcr9 (2.0.0), GHSA-9g45-5xwm-f3wc (2.1.0), RUSTSEC-2026-0461 (3.6.0), RUSTSEC-2026-0457 (3.7.0), RUSTSEC-2026-0462 (3.9.0). Wszystkie poniżej 3.17.0. Trzy dotyczą serwera Streamable HTTP, więc aktualizacje `rmcp` trzeba śledzić.

## Cechy i zależności

`rmcp` bez cech domyślnych, tylko `transport-streamable-http-server` (pociąga `server`). Bez `macros`, `client`, `auth`, `reqwest`. Serwer HTTP: `hyper` (`http1`, `server`), `hyper-util` (`tokio`), `http-body-util`; te trzy są już w `Cargo.lock` przez inne pakiety. Bez `axum`.

Nowe pakiety w drzewie (23): base64 0.23, chacha20, cpufeatures 0.3, httpdate, jiff, jiff-core, jiff-static, pastey, portable-atomic, portable-atomic-util, rand 0.10, rand_core 0.10, ref-cast, ref-cast-impl, rmcp, schemars 1.2, schemars_derive, sse-stream, tinyvec, tinyvec_macros, tokio-stream, unicode-general-category, unicode-normalization. `syn` 3.0.0 przechodzi na 3.0.10.

Licencje nowych pakietów: MIT, Apache-2.0, Unlicense OR MIT, Zlib OR Apache-2.0 OR MIT, Unicode-3.0. Wszystkie pozwalają na użycie komercyjne. Przy dystrybucji binarnej z tą cechą trzeba dołączyć teksty licencji i informacje o autorach. Pięć pakietów MPL-2.0 było w drzewie przed fazą.

## Pułapki
- `allowed_origins` puste wyłącza sprawdzanie `Origin`; trzeba wywołać `enforce_origin_validation()`.
- Domyślny tryb tworzy sesje dla starszych klientów; `NeverSessionManager` i `legacy_session_mode = false` je usuwają.
- Dla 2026-07-28 SDK sam dodaje `resultType`, `ttlMs = 0`, `cacheScope = private`; dla starszych je usuwa.
- `structuredContent` w błędzie narzędzia bywa sprawdzane przez klientów względem schematu wyjścia, więc błąd idzie tylko jako tekst JSON. (Pewność: MEDIUM)
- SDK loguje na `info` każde żądanie bezstanowe.

## Validation Architecture
Testy Rust w module (`cargo test`), z prawdziwym gniazdem i surowym HTTP dla obu er protokołu. Osobno: benchmark (test `#[ignore]` jako host i skrypt node jako obciążenie) oraz próba z prawdziwą aplikacją i zainstalowanym klientem.
