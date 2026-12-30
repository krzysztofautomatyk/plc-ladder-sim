# PLCopen XML

**Plik → Wymiana z CODESYS, OpenPLC i innymi** zapisuje i wczytuje projekt jako PLCopen XML (IEC 61131-10, schemat TC6 2.01).

- **Zapis:** programy w LD, zmienne z adresami `%IX`, `%QX`, `%IW`, wartości początkowe i kolejność wywołań z Main. Markery i rejestry
  idą jako zmienne bez adresu, bo w normie `%M` nakłada bity i słowa na siebie, a w symulatorze nie. Nasz adres stoi w opisie zmiennej,
  więc plik z tej aplikacji wraca taki sam.
- **Odczyt:** programy w LD stają się nowym projektem. Zmienna bez adresu dostaje wolny marker albo rejestr.
- Czego się nie da przenieść, jest pominięte i nazwane na liście: programy w ST, IL, FBD i SFC, własne bloki funkcyjne, typy inne niż
  BOOL, BYTE, WORD, INT, UINT, DINT i REAL, gałąź w gałęzi, linia, która omija inne.

| Aplikacja | PLCopen |
| --- | --- |
| styk zbocza | `contact` z `edge` |
| SET, RESET | `coil` ze `storage` |
| SR (wygrywa kasowanie), RS (wygrywa ustawianie) | `RS` i `SR` normy: tam cyfra 1 stoi przy wejściu, które wygrywa, więc nazwy są odwrotne |
| P_TRIG, N_TRIG | `R_TRIG`, `F_TRIG` |
| porównanie | blok `GT`, `EQ`… i `AND` z zasilaniem |
| MATH, MOVE, CONV | funkcje z `EN` i `ENO` |
| RTO, NORM_X, SCALE_X, MUX z `ELSE` | nie ma ich w normie; idą pod swoją nazwą, z ostrzeżeniem |

**Niesprawdzone:** odczyt naszych plików w CODESYS i OpenPLC. Testy sprawdzają drogę tam i z powrotem oraz budowę pliku według schematu.
