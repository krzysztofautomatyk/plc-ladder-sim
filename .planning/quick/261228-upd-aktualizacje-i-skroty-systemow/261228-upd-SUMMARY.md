# Aktualizacje, skróty systemowe i zapis na Windows

Zadanie zlecone bezpośrednio przez użytkownika (2026-12-28).

## Zmiany

- **Błąd zapisu na Windows:** `save_atomic` otwierał kopię `.bak` tylko do odczytu przed `sync_all`, więc każdy kolejny zapis kończył się „Odmowa dostępu” (`src-tauri/src/desktop.rs`). Cztery istniejące testy to wykrywały; CI działało tylko na Linuksie.
- **Skróty:** `src/shared/lib/keys.ts` ma konwencje macOS, Windows i Linux; Win/Super i AltGr nie są już traktowane jak Ctrl; w wydaniu WebView nie przeładowuje okna klawiszami F5 / Ctrl+R.
- **Aktualizacje:** `tauri-plugin-updater` 2.10 (podpis minisign), komendy `check_update`, `download_update`, `install_update` z wpisami audytu; okno i przycisk w pasku (`src/features/updates/`).
- **Wydania i CI lokalnie:** `scripts/release.mjs`, `release.ps1`, `build-linux.sh`, `setup-linux.sh`, `ci.ps1`; usunięte `ci.yml`, `release.yml`, `local-runner.ps1`.

## Decyzje użytkownika

- Klucz podpisu w `~/.tauri/plc-ladder-sim.key` (bez hasła), poza repozytorium.
- macOS: pliki dokładane do wydania po włączeniu Maca.
- Nic nie uruchamia się na runnerach GitHuba.

## Otwarte

- Build Linux niesprawdzony: WSL nie ma Rusta ani bibliotek (`scripts/setup-linux.sh`, wymaga hasła sudo).
- Build macOS niesprawdzony.
- Wersja nie została podniesiona; instalacje do 1.3.0 włącznie trzeba raz zaktualizować ręcznie.
