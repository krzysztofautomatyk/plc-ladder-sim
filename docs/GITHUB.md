# Projekty na GitHubie / Projects on GitHub

Widok **GitHub** (drzewo projektu, menu File albo `Ctrl+Shift+H`, na Macu `⇧⌘H`). Git nie musi być zainstalowany.

## Jak używać

1. **Zaloguj się.** Do wyboru: konto z GitHub CLI (`gh`), jeśli jest na komputerze, albo token z uprawnieniem `repo`.
   Token zostaje w pęku kluczy systemu (Keychain, Credential Manager, Secret Service).
2. **Wyślij projekt.** Podaj nazwę i wybierz, czy repozytorium ma być prywatne (domyślnie tak). Repozytorium firmy:
   utwórz puste na GitHubie i kliknij przy nim „Wyślij tutaj”.
3. **Zapisuj wersje.** Widok pokazuje, co się zmieniło: programy z sieciami przed zmianą i po niej, tagi, tabele Watch,
   mapę Modbus. „Zapisz wersję i wyślij” robi obie rzeczy, „Tylko zapisz wersję” działa bez internetu.
4. **Pobieraj zmiany** z innego komputera albo od innej osoby. Różne części łączą się same. Gdy obie strony zmieniły ten
   sam program, tag albo tabelę, wybierasz, która wersja zostaje.
5. **Wracaj do starszych wersji** z historii. Powrót to zwykła zmiana, którą zapisujesz jako nową wersję.
6. **Otwórz projekt na innym komputerze** z listy repozytoriów.
7. **Porównaj** gałęzie, wersje albo projekt otwarty w aplikacji („Porównaj wersje”). Drabinka obu stron stoi obok
   siebie: czerwony i `−` to usunięte, zielony i `+` dodane, żółty i `~` zmienione, `↔` przeniesione. Pod siecią jest to
   samo słowami, np. „Czas PT: 2 s → 5 s”. Sieci bez zmian są zwinięte. Z historii i ze zmian prowadzi tam przycisk
   „Pokaż zmiany w drabince”.

Nic nie wysyła się samo. Zapis projektu (`Ctrl+S`, Auto Save) nie tworzy wersji.

Aplikacja wysyła i pobiera tylko domyślną gałąź repozytorium. Inne gałęzie można porównać, ale nie zmieniać. Pull requesty
i issues są na stronie GitHuba. Wizualnie porównują się programy i tagi; tabele Watch, mapa Modbus, pamięć i import z TIA
Portal są tylko wymienione.

## Sign-in through the browser

GitHub needs a registered application for it, and the owner of the application has to register it once:
<https://github.com/settings/developers> → *New OAuth App*, any homepage and callback address, then tick *Enable Device
Flow*. Build with the Client ID (it is public, not a secret):

```bash
PLC_GITHUB_CLIENT_ID=<client id> npm run tauri:build
```

Without it the button is not shown; the other two ways work.

## How it works

The repository has one file, `project.plcproj`, which the application can also open from the disk. Its keys are sorted,
and it leaves out what is not the program: time of saving, layout of the window, the chosen Watch table. Other files of the
repository, such as a README, are never touched.

| Module of `src-tauri/src/github/` | |
| --- | --- |
| `project.rs` | text of the file, differences, joining two versions |
| `repo.rs` | the bare Git repository of a project in the data folder, under `github/`; there are no working files |
| `api.rs` | questions to `api.github.com` |
| `account.rs`, `sign_in.rs` | the token and the ways to get one |
| `compare.rs` | the branches, and two states of the project side by side |
| `problem.rs` | errors as single words; `src/features/github/words.ts` turns them into sentences |
| `commands.rs` | what the window asks for; changes go into the audit trail |

The drawing of a comparison is in `src/features/github/compare/`: `projects.ts` pairs programs, networks and tags,
`elements.ts` the elements of one network (by id, then by content, then by a shared value, so an import with new ids is
still compared), and `NetworkRow.svelte` draws both sides with `LadderNetwork` and its `marks`.

Rules that must stay:

- **Nothing gets lost.** Sending never uses force. Changes that are in no version become one before anything is fetched.
- **The window first, the history second.** A fetched or joined project becomes the last version here (`github_accept`,
  `github_arrived`) only after the window has taken it over. The other way round, a refused question would leave the
  history ahead of the program, and the next version would silently undo the work of somebody else.
- **The token goes only to GitHub.** `Access::covers` checks the address each time, because the settings of Git on the
  computer can redirect it.
- Tests use a folder in place of GitHub and never touch the keychain.
