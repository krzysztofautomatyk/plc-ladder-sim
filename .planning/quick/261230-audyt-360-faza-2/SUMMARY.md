---
status: complete
date: 2026-12-30
---

# Audyt 360°, Faza 2: niezawodność rdzenia Rust

Każde ustalenie zostało najpierw sprawdzone w kodzie. Fazy 3–6 nie są zaczęte.

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 2.1 | polecenia, które kompilują, czytają pliki lub czekają na wątek, działają poza wątkiem okna i oddają wątek Tokio (`waiting`); skan bez zbędnego środowiska Tokio; czekanie na koniec skanu przez `Condvar` | `commands.rs`, `plc/engine.rs` |
| 2.2 | zamknięcie zatrzymuje drabinkę, S7, Modbus i MCP, a na końcu domyka dziennik; aktualizacja: jeden krok naraz, stara paczka zwalnia pamięć; drugie uruchomienie pokazuje okno pierwszego | `lib.rs`, `updates.rs`, `one_instance.rs` |
| 2.3 | dziennik v2: skrót obejmuje każde pole z długością, zapis w osobnym wątku z `sync_all`, odkładanie pełnego pliku także w trakcie pracy, numeracja po uszkodzonym wierszu; na Windows pieczęć końca (HMAC, klucz w Menedżerze poświadczeń); wpisy v1 sprawdzane po staremu | `audit/` |
| 2.3.5 | rejestr poleceń zmieniających stan ma 78 pozycji, a test sprawdza w kodzie, że każde zapisuje wpis; dopisane `S7_UNLOAD`, `S7_SETTINGS`, wyłączenie napędu | `commands/tests/registry.rs`, `s7/commands.rs` |
| 2.4 | bez `bincode`, `chrono`, `dashmap`, `anyhow`, `byteorder`; `tokio` tylko z potrzebnymi częściami; zakaz `unwrap`, `expect` i indeksowania w całym programie; dwa cykle modułów rozcięte | `Cargo.toml`, `plc/compiler/binary.rs`, `stamp.rs`, `industrial_mcp/text.rs` |

**Znaleziony po drodze błąd:** scena projektu, która jest poprawnym JSON, ale nie obiektem, kończyła całą aplikację, gdy klient MCP zmieniał nazwę instalacji. Teraz jest odmowa `BAD_SCENE`.

## Zgodność z tym, co jest na dyskach

- Bajtkod: porównany z `bincode` 1.3.3 bajt po bajcie na 500 losowych programach i na programie demo, przed usunięciem biblioteki. Skróty programów się nie zmieniły; pilnuje tego test ze stałą.
- Dziennik: skróty i teksty czasu porównane z `chrono`; kopia prawdziwego dziennika (1845 wpisów v1) sprawdza się i przyjmuje nowe wpisy.
- Starsza wersja programu nie rozpozna wpisów v2 i zgłosi przerwany łańcuch.

## Czego nie wdrożono i dlaczego

- **Polecenia START, STOP, `get_status` i ustawianie wartości zostają na wątku okna (2.1.1).** Tam zachowują kolejność kliknięć, a po wyniesieniu zapisu dziennika nie czekają na dysk.
- **`close_guard` (2.2.3).** Ustalenie się nie potwierdziło: okno odpowiada także przy otwartym pytaniu, więc nie jest zamykane; jest na to test.
- **`time` zamiast `chrono` (2.4.2).** Użyto `jiff`: jest już w drzewie zależności, a `time` nie podaje czasu lokalnego w programie wielowątkowym na Linux i macOS.
- **`git2` 0.22 (2.4.3).** Wymaga OpenSSL na macOS i Linux, a tego nie da się tu sprawdzić. Błąd dotyczy funkcji, której program nie używa.
- **Pieczęć na macOS i Linux, TPM, syslog (2.3.4).** Bez podpisanych instalatorów macOS pytałby o klucz po każdej aktualizacji. TPM i syslog były opcją.
- **Wpis dla `tia_set_project`, `s7_plant_carry`, `github_merge` (2.3.5).** Pierwsze przekazuje stan okna przy każdej edycji, drugie to ruch części wiele razy na sekundę, a trzecie nic jeszcze nie zmienia.

## Weryfikacja (2026-12-30, Windows 11)

`node scripts/checks.mjs`: wszystko przeszło. Nie sprawdzono: prawdziwy Menedżer poświadczeń (testy celowo go nie dotykają),
drugie uruchomienie i zamykanie w prawdziwym oknie, instalacja aktualizacji, macOS i Linux. Kroki są w `docs/WINDOWS_HANDOFF.md`, krok 6.
