# Projekty na GitHubie

Widok **GitHub** (drzewo projektu, menu File albo `Ctrl+Shift+H`, na Macu `⇧⌘H`). Git nie musi być zainstalowany.
Po angielsku: [en/GITHUB.md](en/GITHUB.md).

## Jak używać

1. **Zaloguj się.** Do wyboru: konto z GitHub CLI (`gh`), jeśli jest na komputerze, albo token z uprawnieniem `repo`.
   Token zostaje w pęku kluczy systemu (Keychain, Credential Manager, Secret Service).
2. **Wyślij projekt.** Podaj nazwę i wybierz, czy repozytorium ma być prywatne (domyślnie tak). Repozytorium firmy:
   utwórz puste na GitHubie i kliknij przy nim „Wyślij tutaj”.
3. **Zapisuj wersje.** Widok pokazuje, co się zmieniło: programy z sieciami przed zmianą i po niej, tagi, tabele Watch,
   mapę Modbus. „Zapisz wersję i wyślij” robi obie rzeczy, „Tylko zapisz wersję” działa bez internetu.
4. **Pobieraj zmiany** z innego komputera albo od innej osoby. Różne części łączą się same. Gdy obie strony zmieniły ten
   sam program, tag albo tabelę, wybierasz, która wersja zostaje. Bloki S7 łączą się blok po bloku, więc pytanie dotyczy tylko tych,
   które zmieniły obie strony. Gdy w czasie wyboru na GitHubie pojawi się nowsza wersja, aplikacja pyta jeszcze raz.
5. **Przechodź między wersjami.** Historia pokazuje datę, autora i opis. Przy każdej wersji jest „Pokaż zmiany graficznie”, „Porównaj z
   obecnym projektem”, „Przejdź do tej wersji” i „Zapisz do pliku…”. Zmiany, których nie ma w żadnej wersji, stają się przedtem wersją
   na tym komputerze. Zmiany zrobione w otwartej starszej wersji zostają przy powrocie jako osobny projekt na
   liście, bo w historii cofnęłyby nowsze wersje. Po przejściu żółty pasek ma przycisk „Wróć do najnowszej wersji”. Historia się nie zmienia, dopóki nie zapiszesz
   starszej wersji jako nowej.
6. **Otwórz projekt na innym komputerze** z listy repozytoriów. Repozytoria z projektem mają oznaczenie „projekt”, a nazwę tego
   właściwego widać na pierwszym komputerze pod nagłówkiem widoku GitHub. Aplikacja szuka plików `.plcproj` na wszystkich gałęziach
   i we wszystkich folderach. Jedyny projekt na głównej gałęzi otwiera od razu. Gdy jest ich tam kilka albo są tylko na innych gałęziach, pyta, który otworzyć, a gdy nie ma żadnego, mówi, gdzie szukała i co można zrobić.
   Projekt, który już jest na tym komputerze i jest połączony, zostaje otwarty i pobiera nowe wersje. Niepołączony zostaje obok jako kopia.
7. **Porównaj** gałęzie, wersje albo projekt otwarty w aplikacji („Porównaj wersje”). Drabinka obu stron stoi obok
   siebie: czerwony i `−` to usunięte, zielony i `+` dodane, żółty i `~` zmienione, `↔` przeniesione. Pod siecią jest to
   samo słowami, np. „Czas PT: 2 s → 5 s”. Sieci bez zmian są zwinięte. Z historii i ze zmian prowadzi tam przycisk
   „Pokaż zmiany graficznie”.
   Bloki S7 stoją obok siebie tak samo: SCL i STL wiersz po wierszu, LAD, FBD i GRAPH jako rysunki z ramkami wokół zmienionych elementów,
   a interfejs, DB i tagi w tabeli.

Kod wpisany w edytorze bloku, ale jeszcze niezapisany, nie należy do projektu. Widok mówi o nim i ma przycisk **Zapisz bloki i pokaż zmiany**.

Nic nie wysyła się samo. Zapis projektu (`Ctrl+S`, Auto Save) nie tworzy wersji.

Projekt wysyła i pobiera jedną gałąź: tę, z której został otwarty, zwykle główną. Inne gałęzie można porównać, ale nie zmieniać. Pull requesty
i issues są na stronie GitHuba. Wizualnie porównują się programy, bloki S7 i tagi; tabele Watch, mapa Modbus, pamięć,
sprzęt i wizualizacja z importu TIA Portal są tylko wymienione.

## Pliki zamiast GitHuba

Menu **Plik** ma też dwa polecenia do wymiany projektów. **Eksportuj kopię projektu** zapisuje cały projekt w jednym pliku
`.plcproj`, a dalszy zapis trafia tam, gdzie dotąd. **Importuj projekt jako osobny** stawia projekt z pliku obok tych, które już są.
Plik wersji z historii otwiera się tak samo.

## Logowanie przez przeglądarkę

GitHub wymaga do tego zarejestrowanej aplikacji. Właściciel programu rejestruje ją raz:
<https://github.com/settings/developers> → *New OAuth App*, dowolna strona domowa i adres zwrotny, potem zaznacza *Enable Device
Flow*. Program buduje się z Client ID (jest jawny, to nie sekret):

```bash
PLC_GITHUB_CLIENT_ID=<client id> npm run tauri:build
```

Bez niego nie ma tego przycisku; dwa pozostałe sposoby działają.

## Jak to działa

Repozytorium utworzone przez aplikację ma jeden plik, `project.plcproj`, który aplikacja otwiera także z dysku. Klucze są w nim posortowane i nie ma w nim tego,
co nie jest programem: czasu zapisu, układu okna i wybranej tabeli Watch. Innych plików repozytorium, na przykład README, program nie
rusza. Projekt z folderu wraca do tego samego folderu.

| Moduł w `src-tauri/src/github/` | |
| --- | --- |
| `project.rs` | tekst pliku, różnice, łączenie dwóch wersji |
| `repo.rs` | gołe repozytorium Git projektu w folderze danych, w `github/`; plików roboczych nie ma |
| `api.rs` | pytania do `api.github.com` |
| `account.rs`, `sign_in.rs` | token i sposoby, żeby go dostać |
| `arrive.rs` | szukanie projektu w repozytorium, otwieranie go i plik wersji |
| `compare.rs` | gałęzie i dwa stany projektu obok siebie |
| `imports.rs` | łączenie importów z TIA Portal blok po bloku |
| `blocks.rs` | bloki S7 obu stron, wypakowane z importu |
| `problem.rs` | błędy jako pojedyncze słowa; w zdania zamienia je `src/features/github/words.ts` |
| `commands.rs` | o co pyta okno; zmiany trafiają do dziennika audytu |

Rysunek porównania jest w `src/features/github/compare/`: `projects.ts` łączy w pary programy, sieci i tagi, `elements.ts` elementy
jednej sieci (po id, potem po treści, potem po wspólnej wartości, więc import z nowymi id też się porównuje), a `NetworkRow.svelte`
rysuje obie strony przez `LadderNetwork` i jego `marks`.

Zasady, które muszą zostać:

- **Nic nie ginie.** Wysyłanie nigdy nie używa siły (*force*). Zmiany, których nie ma w żadnej wersji, stają się wersją, zanim cokolwiek zostanie pobrane.
- **Najpierw okno, potem historia.** Pobrany albo połączony projekt staje się tu ostatnią wersją (`github_accept`, `github_arrived`)
  dopiero wtedy, gdy okno go przejęło. W odwrotnej kolejności odmowa na pytanie zostawiłaby historię przed programem, a następna wersja po
  cichu cofnęłaby cudzą pracę.
- **Token idzie tylko do GitHuba.** `Access::covers` sprawdza adres za każdym razem, bo ustawienia Gita na komputerze mogą go przekierować.
- Testy używają folderu zamiast GitHuba i nigdy nie dotykają pęku kluczy.
