---
status: complete
date: 2026-12-30
---

# Audyt 360°, Faza 0

Każde ustalenie audytu zostało najpierw sprawdzone w kodzie. Fazy 1–6 nie są zaczęte.

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 0.1 | zagnieżdżony klon 1.8.1 (czysty, wszystko na `origin`) w Koszu | katalog główny |
| 0.2 | `npm run structure` działa na Windows, `cargo` i `node` bez `cmd.exe`, pamięć w teście `soak` na Windows, test najdłuższego przebiegu bez pomiaru czasu (pomiar osobno, `--ignored`, w wersji release) | `scripts/`, `plc/modbus/tests/soak.rs`, `industrial_mcp/` |
| 0.3 | koniec RUN zdejmuje wymuszenia `Q`, z wpisem `RELEASE_FORCE` w audycie | `plc/engine.rs`, `plc/memory/forces.rs`, `lib.rs` |
| 0.4 | błąd kompilacji: zapis do `I`, `IW` i do rejestrów timerów i liczników, cewka w gałęzi; styk zbocza zapomina stan po zmianie adresu | `plc/compiler/`, `plc/engine/execute.rs` |
| 0.5 | `TP`: opadające `IN` nie zmienia `PT` trwającego impulsu | `s7/lower/calls.rs` |
| 0.6 | zapis: blokada na plik, ponawianie, gdy plik trzyma inny program, jasny błąd dla pliku tylko do odczytu; wymiana repozytorium GitHub bez okna na utratę | `storage.rs`, `github.rs`, `files.rs`, `tia/service/contents.rs`, `industrial_mcp/control.rs` |
| 0.7 | adresy `R0.3`, mapa R120–R127, wersje, sposób wydawania | `docs/`, `README.md`, `CONTRIBUTING.md` |

## Ustalenia audytu, które się nie potwierdziły

- **Rotacja logów na Windows (0.6.1).** Działa: Rust otwiera pliki z `FILE_SHARE_DELETE`, a test
  `a_full_log_starts_anew_and_only_a_few_old_ones_stay` przechodzi na Windows. Bez zmian.
- **`PT` zapisywane w trakcie odmierzania (0.5.1).** Pomoc TIA Portal V20 (TONR): „The value at the PT input is written to
  the PT parameter in the instance data when the edge changes at the IN input”. Tak było i tak zostaje.
- **`TONR` bez wywołania (0.5.2).** Pomoc tego nie rozstrzyga. Bez zmian; rozstrzygnie PLCSIM (`docs/WINDOWS_HANDOFF.md`, krok 8).

## Weryfikacja (2026-12-30, Windows 11)

`node scripts/checks.mjs`: wszystkie sprawdzenia przeszły (structure, npm audit, cargo audit, fmt, build, svelte-check,
clippy, testy jednostkowe, e2e, `cargo test`). Nie uruchomiono: godzinnego testu `soak`, PLCSIM i testów z działającym TIA Portal.

Dwa wcześniejsze przebiegi stanęły na testach jednostkowych: 2–3 testy, które wczytują całe okno, przekroczyły 30 s,
bo inne programy zajmowały procesor. Limitu nie zmieniono.

**Pułapka środowiska:** w procesach uruchomionych z aplikacji Claude link do folderu utworzony w `%LOCALAPPDATA%\Temp`
nie daje się otworzyć ani usunąć. libgit2 zostawia taki link, gdy sprawdza obsługę linków, i trzy testy `github::tests`
kończą się błędem 145. To nie jest błąd programu: z `TEMP` i `TMP` poza `AppData` przechodzą.

## Do decyzji właściciela

- `.planning/` w publicznym repozytorium (0.1.2).
- Faza 5.1 (CI na GitHub Actions) jest sprzeczna z ustaleniem z `AGENTS.md`, że nic nie działa na maszynach GitHuba.
