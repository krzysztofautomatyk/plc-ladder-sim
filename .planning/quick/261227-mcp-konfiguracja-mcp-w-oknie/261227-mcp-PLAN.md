---
phase: quick-261227-mcp
plan: 01
type: execute
autonomous: true
requirements: [QUICK-261227-mcp]
must_haves:
  truths:
    - "Użytkownik włącza serwer MCP, zakłada i usuwa klientów oraz zmienia port w oknie, bez pliku i zmiennych środowiskowych"
    - "Token pokazuje się raz; w pliku jest tylko skrót"
    - "Okno zapisuje instrukcję dla Claude i Codex oraz plik .mcp.json"
    - "Test połączenia idzie prawdziwą drogą klienta i nazywa krok, który zawiódł"
    - "Usunięty klient traci dostęp od razu, także na otwartym połączeniu"
---

<objective>
Widok konfiguracji MCP zlecony przez użytkownika 2026-12-27: „gdzie w ui jest konfiguracja mcp, diagnostyka, pobranie pliku z instrukcją do np. claude".
</objective>

<decisions>
- Cecha `industrial-mcp` znika: widok ma sens tylko wtedy, gdy serwer jest w aplikacji. Zmienia to D-05 fazy 5. Serwer nadal jest wyłączony, dopóki użytkownik go nie uruchomi, tak jak Modbus.
- Każda zmiana klientów lub portu uruchamia działający serwer od nowa, bo tylko to kończy otwarte połączenia.
- Serwer ma własny wątek i runtime, żeby komendy okna mogły czekać na jego koniec.
- Plik z `PLC_INDUSTRIAL_MCP_CONFIG` jest w oknie tylko do odczytu.
</decisions>
