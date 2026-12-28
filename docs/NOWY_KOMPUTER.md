# Praca na innym komputerze

## 1. Pobierz i przygotuj (Windows)

```powershell
winget install --id Git.Git --exact
```

Otwórz nowe okno terminala, a potem:

```powershell
git clone https://github.com/krzysztofautomatyk/plc-ladder-sim.git
cd plc-ladder-sim
powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1 -Install
```

Skrypt instaluje brakujące programy (Node.js, Rust, Build Tools C++, PowerShell 7, GitHub CLI, Chrome) i zależności. Bez
`-Install` tylko sprawdza. Gdy poprosi o nowe okno terminala, otwórz je i uruchom skrypt jeszcze raz.

```powershell
npm run tauri:dev
```

Pierwszy start kompiluje rdzeń kilka minut. Linux i macOS: [SETUP.md](SETUP.md).

## 2. Czego Git nie przenosi

| Co | Gdzie leży | Jak przenieść |
|---|---|---|
| Klucz podpisu wydań | `%USERPROFILE%\.tauri\plc-ladder-sim.key` | Pendrive albo menedżer haseł. Nigdy do repo, maila ani czatu. Potrzebny tylko do wydań. |
| Projekty aplikacji | tam, gdzie je zapisałeś | Skopiuj pliki `.plcproj`; import z TIA jest w środku. |
| Lista projektów i dziennik audytu | dane aplikacji w profilu Windows | Zapisz ważne projekty przez File → Save As; dziennik zostaje na starym komputerze. |
| Logowanie do GitHuba | system | `gh auth login` |
| Projekty TIA Portal | dysk | Osobno. Danych zakładu nie zapisuj w tym repo. |

Klucz sprawdzisz poleceniem `Test-Path $env:USERPROFILE\.tauri\plc-ladder-sim.key`. Bez niego zainstalowane aplikacje nie
przyjmą kolejnych aktualizacji, więc trzymaj też kopię zapasową.

## 3. TIA Portal

Potrzebny jest STEP 7 V17–V20 ze składnikiem Openness i konto w grupie „Siemens TIA Openness”: w aplikacji **TIA Portal →
Sprawdź dostęp**. Przy pierwszym połączeniu TIA zapyta o zgodę: **Yes to all**. Na nowym komputerze i po każdej zmianie
łącznika pytanie wraca.

## 4. Codzienna praca

```powershell
git pull
```

```powershell
pwsh scripts/ci.ps1
```

`ci.ps1` to wszystkie testy na tym komputerze. Przed przesiadką na drugi komputer zrób commit i `git push`; praca, której nie
ma na GitHubie, tam nie dotrze. Wydanie: [RELEASES.md](RELEASES.md), dla samego Windows `pwsh scripts/release.ps1 -SkipLinux`.

## 5. Ustalenia dla Claude i innych agentów

Zasady są w [CLAUDE.md](../.claude/CLAUDE.md) i [AGENTS.md](../AGENTS.md); pamięć agenta z poprzedniego komputera się nie
przenosi, dlatego najważniejsze ustalenia stoją w `AGENTS.md`, w części „Agreements with the owner”.
