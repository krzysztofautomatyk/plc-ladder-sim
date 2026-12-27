# Phase 5: Przemysłowy serwer MCP tylko do odczytu - Context

**Gathered:** 2026-12-27
**Status:** Ready for planning
**Tryb:** autonomiczny. Użytkownik zatwierdził zakres, `rmcp` i transport (HTTP na loopbacku, w procesie aplikacji, z tokenem). Decyzje D-05..D-20 wybrał agent; użytkownik nie potwierdzał ich pojedynczo.

<domain>
## Phase Boundary

Klient MCP czyta tagi symulatora z istniejącego obrazu procesu. Poza fazą: jakikolwiek zapis i propozycje zmian, historia (projekt nie ma historiana), OPC UA, połączenie z fizycznym sterownikiem, dostęp z sieci, TLS i OAuth, okno do konfiguracji MCP, wdrożenie, push.

Faza dodaje funkcję, choć `PROJECT.md` opisywał etap bez nowych funkcji. Rozszerzenie zakresu zlecił użytkownik 2026-12-27.
</domain>

<decisions>
## Implementation Decisions

### Zatwierdzone przez użytkownika
- **D-01:** Prototyp na symulatorze, tylko do odczytu. Transport: Streamable HTTP na 127.0.0.1 w procesie aplikacji, z tokenem.
- **D-02:** Oficjalny `rmcp`, minimalny zestaw cech; MSRV 1.88 bez zmian.
- **D-03:** Odczyt z istniejącego magazynu; MCP nie powoduje dodatkowego odpytywania PLC.
- **D-04:** Lokalny commit po kontrolach, bez push.

### Uruchamianie i konfiguracja
- **D-05:** Cecha `industrial-mcp`, poza `default`; jej zależności są opcjonalne. Zwykłe wydanie się nie zmienia.
- **D-06:** Serwer startuje tylko, gdy `PLC_INDUSTRIAL_MCP_CONFIG` wskazuje plik JSON. Nieznane pole, zły skrót, powtórzony id lub token, nieznana rola: serwer nie startuje, aplikacja działa. — **Reversibility:** costly — format pliku trafia do użytkowników.
- **D-07:** Plik trzyma tylko SHA-256 tokenu. Token krótszy niż 32 znaki nigdy nie przechodzi. Każdy wpis ma obowiązkową datę ważności, sprawdzaną przy każdym żądaniu.
- **D-08:** Nie ma ustawienia adresu nasłuchu. Port domyślny 5031 (5020 Modbus, 5030 dev MCP).

### Autoryzacja
- **D-09:** Role: `viewer` (4 narzędzia) i `health` (tylko `get_data_health`). Zakres tagów: lista id albo `*`. Narzędzie spoza roli wygląda jak nieistniejące.
- **D-10:** Jeden zasób `plc-sim`. Nieznany zasób, nieznany tag i tag spoza zakresu dają ten sam `ACCESS_DENIED` dla całej paczki.

### Dane
- **D-11:** Identyfikatorem tagu jest `PlcSymbol.id`. Tag z powtórzonym id albo id spoza 1..80 znaków bez znaków sterujących jest pomijany.
- **D-12:** `PlcMemory` liczy rozpoczęte i zakończone aktualizacje obrazu. Odczyt jest ważny, gdy obie liczby są równe i nie zmieniły się w trakcie; inaczej powtarza próbę najwyżej 20 razy co 1 ms, potem `SOURCE_UNAVAILABLE`. Silnik nigdy nie czeka na MCP dłużej niż na zwykły odczyt obszaru. Pojedyncze wartości wpisane między skanami z okna lub przez Modbus są widoczne od razu, każda osobno; granica jest opisana w dokumentacji.
- **D-13:** Wiek liczy się od końca ostatniego skanu (zegar monotoniczny). RUN daje `good`, STOP `uncertain` (z nieznanym wiekiem, bo Q jest zerowane po ostatnim skanie), FAULT `bad` z wartością `null`. Przy każdym wyjściu z RUN czas ostatniego skanu jest kasowany, bo przerwany skan zostawia częściowe wartości; do końca pierwszego skanu jakość to `uncertain`, a świeżość `unknown`. `sourceTimestampUtc` jest `null`, bo symulator go nie ma.
- **D-14:** Typ `d_int` i typ niezgodny z obszarem dają `null`, jakość `unknown` i `TYPE_UNSUPPORTED`: projekt nie definiuje kolejności słów, więc serwer jej nie zgaduje.
- **D-15:** Stronicowanie przez `afterTagId` (kolejność id), a nie przez kursor. Zakres jest sprawdzany na każdej stronie, więc podrobiona wartość niczego nie daje, a serwer nie trzyma stanu ani sekretu.

### Audyt i limity
- **D-16:** Pierwsze wywołanie w serii (autor, narzędzie, wynik) ma wpis, kolejne są liczone i zapisywane raz na 60 s (sprawdza to zegar serwera co 5 s) oraz przy zamknięciu, jak D-10..D-12 fazy 4. Wpis na każde wywołanie pozwalałby klientowi rozdąć dziennik czytany w całości przy starcie.
- **D-17:** Awaria pliku dziennika nie blokuje odczytu (D-07 fazy 4). Nie ma tu zmian, które wymagałyby fail closed.
- **D-18:** Limity: 32 połączenia, w tym 12 na autora, 100 żądań/s na autora, treść 64 KiB, 5 s na nagłówki i bezczynność, 10 s na żądanie, 100 tagów na wywołanie. Żądania bez ważnego tokenu nie mają wspólnego limitu z autorami: dostają 401, a połączenie jest zamykane. Odmowy 401, 403, 408, 413, 429 i brak wolnego połączenia trafiają do audytu jako serie o stałych nazwach; nazwa narzędzia od klienta nigdy nie jest kluczem serii ani treścią wpisu.
- **D-19:** Tryb bezstanowy dla obu er protokołu (`legacy_session_mode = false`), odpowiedzi JSON. Nie ma tabeli sesji do przepełnienia.
- **D-20:** Zdarzenia `rmcp` nie trafiają do żadnego logu (zmienione po audycie, A-1; wcześniej od `warn`), a nagłówek `Authorization` jest usuwany, zanim żądanie trafi do SDK.
</decisions>

<code_context>
## Existing Code Insights
- `src-tauri/src/plc/memory.rs`: `snapshot()` klonuje wszystkie obszary; dla kilku tagów to zbędna praca.
- `src-tauri/src/plc/engine.rs`: `scan_gate` obejmuje skan i każde wyjście z RUN, więc jest miejscem na znacznik aktualizacji.
- `src-tauri/src/plc/write_log.rs`: `Tally` to gotowa reguła „pierwszy wpis, potem liczba".
- `src-tauri/src/dev_mcp.rs`: osobne narzędzie deweloperskie; zostaje bez zmian.
</code_context>

<deferred>
## Deferred Ideas
- Historia, propozycje zmian, OAuth i TLS, okno konfiguracji, unieważnianie tokenu bez restartu.
- SEC-01 (HMAC dziennika) i PERF-01 (rotacja) pozostają w v2.
</deferred>
