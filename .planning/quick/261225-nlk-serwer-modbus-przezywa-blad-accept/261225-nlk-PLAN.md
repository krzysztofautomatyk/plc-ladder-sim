---
phase: quick-261225-nlk
plan: 01
type: tdd
wave: 1
depends_on: []
files_modified:
  - src-tauri/src/plc/modbus.rs
  - src/shared/stores/plc.svelte.ts
  - src/shared/stores/plc.modbusWatch.test.ts
  - src/app/App.svelte
  - docs/MODBUS.md
autonomous: true
requirements: [QUICK-261225-nlk]

must_haves:
  truths:
    - "Błąd przyjęcia połączenia nie kończy serwera: podłączeni klienci działają dalej, a po ustąpieniu przyczyny serwer przyjmuje następnych"
    - "Dopóki serwer nie może przyjmować połączeń, last_error podaje powód; znika, gdy przyjmowanie znów działa"
    - "Połączenie zerwane przez klienta przed przyjęciem nie jest błędem serwera"
    - "Okno samo dowiaduje się o stanie serwera, bez kliknięcia, i pokazuje powód"
    - "Odpytywanie nie cofa wyniku kliknięcia i nie zmienia portu wpisywanego w formularzu"
    - "Trwający błąd nie zapełnia widoku Logs"
  artifacts:
    - path: "src-tauri/src/plc/modbus.rs"
      provides: "keep_accepting: pętla, która po błędzie accept próbuje dalej"
    - path: "src/shared/stores/plc.svelte.ts"
      provides: "watchModbus: stan serwera co sekundę"
  key_links:
    - from: "src-tauri/src/plc/modbus.rs"
      to: "src/features/modbus/ModbusConfigView.svelte"
      via: "ModbusStatus.last_error, get_modbus_status, watchModbus"
---

<objective>
`Server::serve` z `tokio-modbus` kończy się przy pierwszym błędzie `accept`, na przykład gdy procesowi zabraknie deskryptorów plików. Nasza pętla kończyła wtedy cały serwer, rozłączała klientów i zostawiała pusty `last_error`. Okno pokazywało dalej "LISTENING", bo o stan pyta tylko po kliknięciu.
</objective>

<decisions>
- Serwer nie kończy się sam przy żadnym błędzie `accept`. Próbuje co sekundę i pokazuje powód. Rozróżnianie błędów trwałych dodałoby gałąź, której nie da się wiarygodnie sprawdzić, a `Disable Modbus` i `Enable Modbus` otwierają port od nowa.
- Bez limitu połączeń i bez rozłączania bezczynnych klientów: to byłaby nowa funkcja.
- Bez nowego wpisu w audycie: serwer się nie zatrzymuje, więc stan się nie zmienia.
</decisions>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1: Serwer przeżywa błąd accept</name>
  <files>src-tauri/src/plc/modbus.rs</files>
  <action>Wydziel pętlę do funkcji, której test podaje własne wyniki accept. RED na dotychczasowym zachowaniu, potem poprawka. last_error dzielony z wątkiem serwera; stop czyści go po zakończeniu wątku.</action>
  <verify>cd src-tauri && cargo test --all-features && cargo clippy --all-targets --all-features -- -D warnings && cargo fmt --all -- --check</verify>
  <done>Testy nie przechodzą przed poprawką i przechodzą po niej.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: Okno pokazuje powód samo</name>
  <files>src/shared/stores/plc.svelte.ts, src/shared/stores/plc.modbusWatch.test.ts, src/app/App.svelte</files>
  <action>watchModbus pyta co sekundę. Odpowiedź starsza niż wynik kliknięcia jest pomijana. Nowy powód trafia też na pasek komunikatów.</action>
  <verify>npm run test && npm run check && npm run build</verify>
  <done>Testy nie przechodzą przed zmianą i przechodzą po niej.</done>
</task>

<task type="auto">
  <name>Task 3: Dokumentacja i próba w osobnej kopii</name>
  <files>docs/MODBUS.md</files>
  <action>Opisz zachowanie. Uruchom kopię z niskim limitem deskryptorów, zajmij je połączeniami, sprawdź klienta, okno i powrót; to samo na kopii sprzed poprawki.</action>
  <verify>Kopia sprzed poprawki traci serwer, kopia z poprawką nie.</verify>
  <done>Definicja ukończenia z AGENTS.md przechodzi.</done>
</task>

</tasks>
