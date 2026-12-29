---
status: complete
date: 2026-12-29
---

# Projekty na GitHubie

- **Gdzie:** `src-tauri/src/github/`, `src/features/github/`; opis i zasady w `docs/GITHUB.md`.
- **Działanie:** publikacja (domyślnie prywatnie), wersje, wysyłanie, pobieranie, łączenie, historia, powrót do wersji. Nic nie wysyła się samo, nigdy nie ma force push.
- **Porównywarka:** `src/features/github/compare/` i `github/compare.rs`; gałęzie, wersje i otwarty projekt, drabinka obu stron z kolorami i słowami, tagi w tabeli.
- **Granice:** wysyła i pobiera tylko gałąź domyślną (inne można porównać), bez PR i issues; nowe repozytorium tylko na własnym koncie.
- **Naprawione po e2e:** po przywróceniu i pobraniu wersji widok GitHub się zamykał, a komunikat o wyniku znikał.
- **Naprawione po próbie na GitHubie:** projekt bez pliku pytał systemowym oknem o miejsce zapisu i wysyłanie na nie czekało.
- **Wyjątek audytu:** RUSTSEC-2026-0706 (`git2` 0.21), powód w `src-tauri/.cargo/audit.toml`.

Sprawdzone: build, vitest (1258), svelte-check 0/0, struktura, fmt, clippy, cargo test (630), e2e (147), npm audit; widok w prawdziwym oknie na macOS.
`cargo audit` zgłasza 3 nieutrzymywane pakiety (`zbus_names`, `zvariant`, `zvariant_derive`), tak jak przed zmianą.
Na prawdziwym GitHubie (prywatne repozytorium próbne, macOS): publikacja, wysłanie, pobranie cudzej zmiany, przywrócenie, porównanie z gałęzią.
Nie sprawdzono: pobrania nowej gałęzi przez samą aplikację z GitHuba (jest test w Ruście; próba stanęła na zgodzie pęku kluczy), logowania przez przeglądarkę (brak Client ID), Windows i Linux.
