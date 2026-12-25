---
phase: 04
review: 04-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: fixed
    title: "Wpis o zapisie klienta może wyprzedzić MODBUS_START i MODBUS_SET_PORT"
  - id: WR-02
    severity: warning
    disposition: fixed
    title: "Żaden test nie zauważa, że wpis o przełączeniu zgody wyszedł spod blokady"
  - id: IN-01
    severity: info
    disposition: open
    title: "Opis widoku i nagłówek audit.rs nadal mówią tylko o operatorze i systemie"
  - id: IN-02
    severity: info
    disposition: open
    title: "Test kolumny Actor przechodzi po usunięciu komórki z autorem"
  - id: IN-03
    severity: info
    disposition: open
    title: "Testy komend nie pilnują, że wpisy MODBUS_START i MODBUS_SET_PORT są w domknięciu"
open: 3
total: 5
recorded: 2026-12-25T15:43:17Z
---

WR-01 i WR-02 poprawiono w `7f938b2`. Test `no_client_is_served_before_the_start_or_port_change_is_recorded` najpierw nie przechodził ("served too early"). `gate_command_and_writes_keep_their_order` wykrywa wpis wyjęty spod blokady w 20 z 20 uruchomień (przy 1000 przełączeń tylko w 6 z 10, dlatego jest ich 10 000).

- **IN-01:** podtytuł poprawiony w `674deaf` decyzją użytkownika przy UAT (D-24). Uwaga zostaje otwarta tylko z powodu komentarza w `audit.rs:2`, który jest poza zakresem fazy i nie wpływa na działanie.
- **IN-02:** komórki sprawdza próba w oknie. Test w repozytorium wymagałby wydzielenia wiersza tabeli do osobnego komponentu, czyli pliku spoza zakresu fazy; nowa zależność nie jest do tego potrzebna.
- **IN-03:** przy obu wywołaniach w `commands.rs` jest komentarz, dlaczego wpis musi być w domknięciu. Samą blokadę pilnuje test w `modbus.rs`; testu komend nie dodano, bo błąd pojawiał się w około 0,2% prób i test wykrywałby go losowo.
