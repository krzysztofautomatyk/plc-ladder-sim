---
phase: quick-261227-eng
plan: 01
type: execute
autonomous: true
requirements: [QUICK-261227-eng]
must_haves:
  truths:
    - "Klient AI z rolą engineer pisze program, tagi, wartości początkowe i mapę Modbus, sprawdza je i testuje bez dotykania symulatora"
    - "Symulator zmienia się dopiero po kliknięciu użytkownika, a użytkownik widzi dokładnie to, co zostanie wgrane"
    - "Odrzucenie z uwagą wraca do AI, a zastosowany projekt można cofnąć"
    - "Test AI liczy tak samo jak silnik"
---

<objective>
Zlecenie użytkownika 2026-12-27: tryb, w którym AI przez MCP pisze program PLC i przygotowuje mapę rejestrów Modbus TCP.
</objective>

<decisions>
- Sieci jako tekst (`notation.rs`), a nie JSON elementów: krócej, czytelnie dla człowieka, błąd wskazuje znak. Oba programy z aplikacji wracają z tekstu z tym samym działaniem.
- AI nie wgrywa programu. Nie ma też przełącznika, który by na to pozwalał.
- Test używa `execute_scan` prawdziwego silnika na osobnej pamięci, w czasie wirtualnym.
- Wpisy mapy są domyślnie tylko do odczytu, a adresy spoza mapy niedostępne.
</decisions>
