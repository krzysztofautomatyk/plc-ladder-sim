# Sieć ośmiu pompowni ścieków

`programs/siec_pompowni.plcproj` to gotowy projekt: osiem pompowni, z których każda pracuje sama, a jej ścieki płyną do następnej.
Gdy pompa ruszy, po kilku sekundach odbiorca ma większy dopływ. Wszystkie nazwy i liczby są wymyślone.

Otwórz go przez **Plik → Otwórz projekt**, naciśnij **RUN** i wybierz tabelę Watch „Sieć: kto do kogo tłoczy".

## Kto do kogo tłoczy

| Pompownia | Tłoczy do | Po czasie | Zbiornik | Stop / start / dołącz, mm | Wysoki / przelew, mm | Jedna / dwie pompy | Rejestry |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PS-01 Lipowa | PS-03 Młyńska | 4 s | 1200 x 3000 mm | 600 / 1200 / 1500 | 2000 / 2400 | 9 / 15 l/s | R100-R199 |
| PS-02 Ogrodowa | PS-03 Młyńska | 6 s | 1200 x 2800 mm | 500 / 1000 / 1300 | 1800 / 2200 | 7 / 12 l/s | R200-R299 |
| PS-03 Młyńska | PS-05 Rynek | 5 s | 1800 x 3500 mm | 600 / 1300 / 1700 | 2300 / 2800 | 17 / 29 l/s | R300-R399 |
| PS-04 Polna | PS-05 Rynek | 7 s | 1500 x 3200 mm | 600 / 1200 / 1600 | 2100 / 2600 | 11 / 19 l/s | R400-R499 |
| PS-05 Rynek | PS-08 Nadrzeczna | 6 s | 2200 x 4200 mm | 700 / 1500 / 2000 | 2700 / 3400 | 28 / 48 l/s | R500-R599 |
| PS-06 Leśna | PS-07 Kolejowa | 5 s | 1500 x 3400 mm | 550 / 1250 / 1650 | 2200 / 2700 | 13 / 22 l/s | R600-R699 |
| PS-07 Kolejowa | PS-08 Nadrzeczna | 8 s | 1800 x 3800 mm | 650 / 1350 / 1800 | 2400 / 3000 | 18 / 31 l/s | R700-R799 |
| PS-08 Nadrzeczna | Oczyszczalnia | 5 s | 3000 x 5000 mm | 800 / 1900 / 2600 | 3400 / 4200 | 45 / 78 l/s | R800-R899 |

## Programy

- **Main** liczy sekundę. Wynik nie zależy od czasu skanu i się nie spóźnia.
- **PS01_Lipowa** do **PS08_Nadrzeczna** są takie same, tylko z innymi liczbami. Najpierw jest obiekt (dopływ, zbiornik, przelew, prąd i moc),
  potem czujniki, nastawy, sterowanie, ostrzeżenia i alarmy.
- **SIEC** ma dla każdego rurociągu cztery sieci: tłoczy P1, tłoczy P2, ścieki w drodze, ścieki dopływają do odbiorcy.

Bilans jest dokładny: liczby są całkowite, w dziesiątych litra na sekundę, i nic nie ginie przy zaokrągleniu.

## Modbus

- Pompownia numer n ma rejestry R(100n) do R(100n + 99), pod takim samym adresem holding.
- Adresy 0 do 7 to IW0 do IW7: stan sterownika, licznik skanów i czas skanu.
- Zapis działa tylko w nastawach i poleceniach, czyli od 40 do 49, od 70 do 77 i od 80 do 86. Inne adresy odpowiadają wyjątkiem 0x02.
- Złe progi nie zatrzymują sterownika. Jest alarm „Złe nastawy", a pompami sterują pływaki.
- Polecenie działa, gdy rejestr ma 1. Każda inna liczba znaczy to samo co 0.

Umowa z systemem SCADA jest w `scripts/pump_network/contract.json`.

## Usterki, których nie ma w Modbus

Zanik fazy, brak potwierdzenia stycznika i wilgoć w pompie to wejścia I10 do I14 (PS-01), I20 do I24 (PS-02) i tak dalej. Przełącza się je
w tabeli Watch danej pompowni.

## Start bez użytkownika

Domyślnie nic nie uruchamia się samo: serwer Modbus jest wyłączony, a zapis zabroniony. Zmienna środowiskowa włącza to dla jednego uruchomienia:

```powershell
$env:PLC_SIM_AUTOSTART = "D:\plc\siec_pompowni.plcproj"
$env:PLC_SIM_AUTOSTART_CYCLE_MS = "100"
Start-Process .\plc-ladder-sim.exe
```

| Zmienna | Znaczenie |
| --- | --- |
| `PLC_SIM_AUTOSTART` | ścieżka pliku `.plcproj`; bez niej nie dzieje się nic |
| `PLC_SIM_AUTOSTART_PORT` | port Modbus; bez niej 5020 |
| `PLC_SIM_AUTOSTART_CYCLE_MS` | czas cyklu od 5 do 100 ms; bez niej 20 ms |
| `PLC_SIM_AUTOSTART_RETAIN` | plik pamięci podtrzymywanej, na przykład `D:\plc\pamiec.json`; bez niej każdy start zaczyna od wartości z projektu |

Okno otwiera się jak zwykle. Aplikacja wczytuje projekt z pliku, przechodzi do RUN, zezwala na zapis i włącza serwer Modbus, nadal tylko na
`127.0.0.1`. Gdy pliku jeszcze nie ma albo port jest zajęty, próbuje co 5 s. Start jest w dzienniku audytu. To, czego zabrania administrator
(`policy.json`), pozostaje zabronione.

Projekt zawsze pochodzi z pliku. Zmiany programu zrobione w oknie zapisz do tego pliku.

### Pamięć podtrzymywana

Z `PLC_SIM_AUTOSTART_RETAIN` sterownik po ponownym uruchomieniu pracuje dalej od tego, co miał:

- **Zostają:** nastawy, liczniki, objętości w zbiornikach i rurociągach, tryb Auto albo Ręka, odstawienie pomp, wyciszenie i awarie z pamięcią.
- **Nie zostają:** polecenia jednorazowe, załączenie pomp w trybie Ręka, symulacja usterek i znak życia.

Zapis jest co 10 s i przy zamknięciu aplikacji. Nagłe wyłączenie komputera może więc cofnąć wartości o najwyżej 10 s. Poprzedni plik zostaje jako
`.bak` i jest używany, gdy główny jest uszkodzony. Gdy nie ma żadnego dobrego pliku albo pochodzi on z innego projektu, start jest od wartości z projektu,
a powód jest w logu i w dzienniku audytu. Inny program wczytany w oknie nie nadpisuje pliku.

Pompy ruszają najwcześniej 5 s po starcie, a każde ruszenie liczy się raz. Alarm, który trwa, po starcie znowu czeka na potwierdzenie.

Co zostaje, mówi projekt: wpis `retain` w metadanych programu Main. Tworzy go `scripts/pump_network/build.py`. Żeby zacząć od nowa, zamknij
aplikację i usuń oba pliki.

Osobna kopia aplikacji, z własnym folderem danych i bez aktualizacji, powstaje tak:

```bash
npx tauri build --no-bundle --config src-tauri/tauri.evo.conf.json
```

## Zmiana projektu

Projekt powstaje ze skryptu. Zmień `scripts/pump_network/` i uruchom:

```bash
python scripts/pump_network/build.py
python scripts/pump_network/modbus_check.py --minutes 15
```

Drugi skrypt sprawdza działający symulator przez Modbus TCP. Zmienia nastawy i włącza usterki, a na końcu przywraca wszystko. Z `--watch` tylko czyta.
