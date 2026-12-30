---
status: open
date: 2026-12-30
---

# Wspólna weryfikacja po audycie 360°

Cel: sprawdzić to, czego nie pokazały testy automatyczne. Zaczynamy od stanu `447558a` na `main`.
Szczegóły kroków: [`docs/WINDOWS_HANDOFF.md`](../../../docs/WINDOWS_HANDOFF.md).

## Zasady

- Idziemy po kolei, jeden etap naraz. Po każdym punkcie wpisuję wynik: **OK**, **BŁĄD** (co się stało) albo **POMINIĘTE** (dlaczego).
- Błąd najpierw odtwarzam testem, potem poprawiam i powtarzamy ten sam punkt. Błąd, który psuje dane albo projekt TIA, zatrzymuje etap.
- TIA Portal: tylko nowy projekt próbny albo kopia. Na pytania o dostęp i hasła odpowiadasz Ty. Nic nie idzie do prawdziwego sterownika.
- Commit, wypchnięcie i wydanie tylko na Twoje polecenie.

## Co jest na tym komputerze (sprawdzone 2026-12-30)

| Potrzebne | Stan |
| --- | --- |
| TIA Portal V17 i V19, konto w grupie *Siemens TIA Openness* | jest |
| PLCSIM V19 i PLCSIM Advanced V6 | zainstalowane; licencji nie sprawdzono |
| Klucz podpisu aktualizacji | jest |
| WSL Ubuntu 22.04 | jest, ale bez Rust i WebKit, a Node.js to 20.19 (trzeba 22.12) |
| CODESYS, OpenPLC Editor | nie znaleziono CODESYS; OpenPLC nie ma na liście programów |
| NVDA | nie ma |

## Etap 1. Aplikacja w prawdziwym oknie

Ja uruchamiam `npm run tauri:dev`, Ty klikasz i mówisz, co widzisz.

| Nr | Co robimy | Zaliczone, gdy | Wynik |
| --- | --- | --- | --- |
| 1.1 | Przykład S7 działa, otwieramy *Statistics* do edycji, mysz na zmiennej | wartość zmienia się razem z symulacją | **OK** 2026-12-30 |
| 1.2 | W tym samym bloku wpisujemy przypisanie o złym typie | jest ostrzeżenie, a po poprawce znika | **OK** 2026-12-30 w prawdziwym oknie (`npm run test:desktop`): błąd nieznanej funkcji i cała lista. Po drodze poprawione: lista znikała za nazwą w cudzysłowie |
| 1.3 | Przykład S7 → Instalacja → **Edytuj opis**: zmiana nazwy toru, zastosowanie | linia dalej działa, nazwa jest nowa | |
| 1.4 | Pierwsze ćwiczenie rozwiązane ręcznie, bez gotowego rozwiązania | maszyna rusza się z PLC, ćwiczenie zaliczone | |
| 1.5 | Zamknięcie i ponowny start | postęp ćwiczeń został | |
| 1.6 | CSV z postępami otwarty w Excelu | polskie litery i kolumny są poprawne | |
| 1.7 | Program z `SR`, `LIMIT` i `CTUD` w drabince | działa zgodnie z opisem bloków w pomocy | |

### Zgłoszenia z etapu 1

| Zgłoszenie | Przyczyna i zmiana |
| --- | --- |
| Na belce STOP, choć symulacja S7 pracuje | belka znała tylko drabinkę; teraz Start, Stop i stan należą do tego sterownika, na który się patrzy |
| Nieznana funkcja SCL bez błędu | sprawdzania nie było; błędem jest nieznana funkcja, brak parametru, średnika albo wartości, nazwa bez `#` |
| Podpowiedzi jak w Visual Studio | od pierwszej litery, z szablonami, funkcjami i opisem parametrów |
| Zmiana wartości myszą | suwak i ±1, ±10, ±100 w oknie wartości; w Watch suwak z Min i Max dla zmiennej |
| Klik w pasku ma zmieniać zaznaczony element | zmienia element tego samego rodzaju, bez zaznaczenia dodaje; czerwony × usuwa |
| GitHub nie pokazuje zmian w blokach S7 | import był pomijany; teraz bloki stoją obok siebie, a niezapisany kod jest zgłaszany |
| Dwa programy w drzewie projektu S7 | jedno drzewo i jeden sterownik; pusta druga drabinka jest ukryta, Watch i mapa Modbus zostają |
| Projekty i ulubione zajmują nawigator | nawigator pokazuje tylko otwarty projekt; historia otwieranych jest w menu Plik |
| W bloku S7 nie da się klikać elementów ani dodać do Watch | podgląd wartości tylko zaznaczał; teraz klik daje menu (ustaw, wymuś, Watch, zmień), a panel Watch ma zmienne S7 |
| Instrukcje obok Watch i cztery paski nad blokiem | jeden prawy panel z zakładkami i zmienną szerokością; dwa paski, reszta w menu |

## Etap 2. TIA Portal V19

Najważniejszy etap: tu pomyłka może zepsuć czyjś projekt. Ja uruchamiam testy, Ty odpowiadasz na pytania TIA Portal o dostęp.
Folder próbny jest poza repozytorium. Ścieżka musi mieć ukośniki `/`, bo tak porównuje ją test.

```powershell
$env:TIA_LAB = "C:/TIA-LAB/stacja"; $env:TIA_NAME = "Lab"; $env:TIA_STATION = "station"
cargo test --manifest-path src-tauri/Cargo.toml --lib tia_lab_new -- --ignored --nocapture
```

| Nr | Co robimy | Zaliczone, gdy | Wynik |
| --- | --- | --- | --- |
| 2.1 | Nowy projekt z przykładową przepompownią (polecenie wyżej) | kompilacja w TIA: 0 błędów | |
| 2.2 | Przepompownia ma tylko LAD, więc dodajesz w TIA po jednym małym bloku FBD, STL, SCL i GRAPH (opiszę jakie) i zostawiasz projekt otwarty; ja uruchamiam `tia_lab_blocks`. Zamiast tego może być **kopia** Twojego projektu z tymi językami | LAD, FBD, STL, SCL i GRAPH wróciły, 0 błędów, brak różnic. Napis `NO BLOCK IN …` znaczy, że języka nie sprawdzono | |
| 2.3 | To samo ręcznie: *Więcej → Wyślij do TIA…* | plan pokazuje dokładnie to, co się zmieniło w TIA | |
| 2.4 | Drugi projekt próbny bez `TIA_STATION`, potem `tia_lab_transfer` i `tia_lab_sync` | oba testy przechodzą | |
| 2.5 | Program z `MATH`, `MOVE`, `CMP` na DINT i REAL, `CONV` oraz `CTUD` z `zero=` | import, kompilacja i odczyt z powrotem bez różnic | |
| 2.6 | Pierwszy `LIMIT` w bloku, w którym go nie było | kompiluje się | |
| 2.7 | Drabinka z `SR` wysłana do TIA | program odmawia i podaje nazwę instrukcji | |
| 2.8 | Import z celowym błędem kompilacji, potem jedno **Cofnij** w TIA | projekt jest jak przed importem | |
| 2.9 | Powtórka 2.1 i 2.2 w V17 (na końcu, osobny projekt) | jak wyżej; ustalimy wtedy CPU znane V17 | |

Projekt wielu osób (Multiuser) sprawdzamy tylko, jeśli masz serwer Multiuser.

## Etap 3. Porównanie z PLCSIM

Od tego zależy, czy wolno mówić, że symulator zachowuje się jak S7-1500. Ja przygotowuję po jednym małym programie i tabelę wejść,
Ty ładujesz go do PLCSIM. Wyniki trafiają do [`COMPATIBILITY.md`](../../../docs/COMPATIBILITY.md).

| Nr | Co porównujemy | Wynik |
| --- | --- | --- |
| 3.0 | PLCSIM uruchamia się z ważną licencją i przyjmuje pusty program | |
| 3.1 | TON, TOF, TP, TONR: kilka odczytów `Q` w cyklu, zmiana `PT` w trakcie, impuls jednego cyklu | |
| 3.2 | CTU, CTD, CTUD na granicach −32 768 i 32 767, `R` razem z `LD` | |
| 3.3 | INT i DINT: przepełnienie, dzielenie przez zero, zaokrąglanie `Int := Real` | |
| 3.4 | `R_TRIG` w pierwszym cyklu przy włączonym wejściu | |
| 3.5 | OB cykliczny 100 ms z przesunięciem 30 ms, liczba startów w 10 s | |
| 3.6 | Zły indeks tablicy z OB121 i bez niego, S7-1200 i S7-1500 | |
| 3.7 | GRAPH: rozgałęzienie, Interlock, Supervision, akcje, trzy tryby | |
| 3.8 | STL: przesunięcia ponad 16, wskaźniki, `RLO` po `=` | |

Zaliczone, gdy wynik jest taki sam. Różnicę naprawiamy albo opisujemy w dokumentacji, nigdy nie przemilczamy.

## Etap 4. Linux

| Nr | Kto | Co | Zaliczone, gdy | Wynik |
| --- | --- | --- | --- | --- |
| 4.1 | Ty | w Ubuntu, w folderze repozytorium: `bash scripts/setup-linux.sh` (pyta o hasło) | kończy się słowem `Ready` | |
| 4.2 | Ty | Node.js 22.12 lub nowszy w Ubuntu | `node -v` to pokazuje | |
| 4.3 | Ja | testy Rust i budowa w Linuksie | wszystko przechodzi, powstają pakiety | |
| 4.4 | Razem | instalacja i start pakietu | okno się otwiera, przykład działa | |

## Etap 5. Wydanie

Wydajemy 1.17.0 z `main` (D1), dopiero po etapach 1, 2 i 4. Pliki dla Maca trzeba dobudować na Macu.
GitHub wskazuje dziś 1.10.0 jako najnowsze wydanie i to ostatnie z instalatorami Windows, więc aktualizację sprawdzamy od niej.

| Nr | Co robimy | Zaliczone, gdy | Wynik |
| --- | --- | --- | --- |
| 5.1 | Wydanie nowym skryptem jako szkic | są instalatory, `.sig`, SBOM i `SHA256SUMS.txt` z podpisami | |
| 5.2 | `npm run advisories` na wydaniu z SBOM | czyta SBOM z wydania, nic otwartego | |
| 5.3 | Instalacja 1.17.0 na 1.10.0 | projekty, ustawienia i dziennik audytu zostały | |
| 5.4 | Publikacja, na Twoje polecenie | starsza wersja proponuje aktualizację i ją instaluje | |
| 5.5 | Logowanie do GitHuba przed aktualizacją i po niej | dalej zalogowany | |

## Etap 6. Dodatkowe programy

Każdy wymaga instalacji przez Ciebie, można je pominąć bez wpływu na resztę.

| Nr | Co robimy | Zaliczone, gdy | Wynik |
| --- | --- | --- | --- |
| 6.1 | Eksport PLCopen (`SR`, `LIMIT`, `CTUD`, gałąź) do CODESYS i OpenPLC Editor | plik się otwiera, a po powrocie program jest ten sam | |
| 6.2 | NVDA bez myszy: pierwsze ćwiczenie od początku do końca | da się skończyć, każdy klawisz to jedno zdanie | |
| 6.3 | NVDA: LAD, FBD, GRAPH, wizualizacja, instalacja, wykres | nic nie jest czytane dwa razy ani pomijane | |

## Decyzje właściciela (przyjęte 2026-12-30)

| Nr | Sprawa | Decyzja |
| --- | --- | --- |
| D1 | Szkic 1.16.0 | nie publikujemy, szkic zostaje na GitHubie. Nie ma w nim poprawek z audytu. Następne wydanie to **1.17.0**, po etapach 1, 2 i 4 |
| D2 | Certyfikaty | na razie nie kupujemy. Najpierw Windows, gdy program ma trafić do firm; Apple, gdy są użytkownicy Maca |
| D3 | Sprzedaż | zostaje MIT, bez EULA, plików licencji i wersji próbnej |
| D4 | Wsparcie i podatności | poprawki dostaje najnowsza wersja, bez obiecanej daty końca. Zgłoszenia przez *Report a vulnerability* na GitHubie. Rola producenta według CRA: przy decyzji o sprzedaży, z prawnikiem |
| D5 | `.planning/` | zostaje w publicznym repozytorium |
| D6 | Codzienne `npm run advisories` | po wydaniu 1.17.0, pierwszym z listą części |

## Koniec

Etapy 1 i 2 są zaliczone albo mają opisane błędy, etapy 3–6 mają wynik lub powód pominięcia, a każda decyzja jest wpisana.
Wyniki przenoszę wtedy do `docs/WINDOWS_HANDOFF.md`, `docs/COMPATIBILITY.md` i `docs/TIA_PORTAL.md` (także w `docs/en/`).
