/** The instruction for an MCP client in Polish. `english.ts` says the same in English. */
import { claudeCommand, CLAUDE_REMOVE, mcpJson, programs, scopeText, SERVER_NAME, SET_TOKEN, TOKEN_VARIABLE, type ClientAccess } from "../clientFiles";

const ENGINEERING = [
  "- `get_engineering_guide`, `get_project`: opis języka i bieżący projekt",
  "- `check_project`: kompilacja i kontrola bez wgrywania",
  "- `test_program`: próba w osobnym symulatorze, w czasie wirtualnym",
  "- `submit_proposal`, `get_proposal`: propozycja do Twojej oceny i jej wynik",
  "- `s7_list_items`, `s7_read_item`, `s7_find`: bloki, zmienne i ekrany projektu z TIA Portal",
  "- `s7_get_status`, `s7_read_values`: stan i wartości symulowanego sterownika S7",
  "- `s7_test_program`: próba programu S7 na osobnej kopii, w czasie wirtualnym",
  "- `s7_get_scene`: sygnały startowe, wykaz wejść i wyjść, instalacja i wizualizacja projektu, z opisem formatu",
  "- `get_app_state`: symulacja drabinki, Modbus, dziennik audytu i ostrzeżenia",
];

const OPERATING = [
  "- `s7_control`, `s7_write_values`, `s7_force_values`, `s7_plant`: sterowanie symulacją S7",
  "- `s7_save_scene`: sygnały startowe, obsługa linii, jej wizualizacja 2D i rozmieszczenie sygnałów (do Twojego zatwierdzenia)",
  "- `s7_set_start_values`: wartości startowe w blokach danych",
  "- `control_simulation`, `write_values`, `force_values`: sterowanie symulacją drabinki",
];

export function polish(a: ClientAccess): string {
  const secret = `> W tym pliku nie ma tokenu. Kto ma token, może ${a.role === "operator" ? "sterować symulacją" : programs(a.role) ? "czytać cały projekt" : "czytać tagi"}, więc nie zapisuj go w plikach projektu ani w repozytorium. Pokazuje się tylko raz, przy tworzeniu klienta. Jeśli go nie masz, usuń klienta w aplikacji i dodaj go od nowa.`;
  const tools =
    a.role === "health"
      ? "- `get_data_health`: czy symulator pracuje i jak stare są dane"
      : [
          "- `list_assets`: dostępny zasób i liczba tagów",
          "- `describe_tags`: nazwy, adresy i typy tagów",
          "- `read_tag_values`: wartości od 1 do 100 tagów z jednego skanu",
          "- `get_data_health`: czy symulator pracuje i jak stare są dane",
          ...(programs(a.role) ? ENGINEERING : []),
          ...(a.role === "operator" ? OPERATING : []),
        ].join("\n");
  const question =
    a.role === "health"
      ? "Sprawdź przez plc-sim, czy symulator PLC pracuje."
      : a.role === "operator"
        ? "Sprawdź przez plc-sim otwarty projekt S7, uruchom symulację i powiedz, dlaczego napęd nie startuje. Jeśli pomoże zmiana wartości startowej, zmień ją i sprawdź jeszcze raz."
        : a.role === "engineer"
          ? "Napisz przez plc-sim program sterowania dwiema pompami z naprzemienną pracą, przetestuj go, przygotuj mapę Modbus TCP dla SCADA i prześlij mi propozycję."
          : "Pokaż przez plc-sim listę tagów i odczytaj ich bieżące wartości.";
  return `# Połączenie z PLC Ladder Simulator przez MCP

Klient: \`${a.id}\` · dostęp: ${scopeText(a)} · ważny do: ${a.expiresAt.slice(0, 10)}

${secret}

## Zanim zaczniesz

1. Uruchom PLC Ladder Simulator Pro na tym samym komputerze.
2. Otwórz **MCP (AI)** w drzewie projektu i kliknij **Uruchom serwer**. Po każdym starcie aplikacji serwer jest wyłączony.
3. Kliknij **▶ RUN**, żeby wartości były aktualne.

## Token

Kliknij **Kopiuj token** w aplikacji i zapisz go w zmiennej środowiskowej \`${TOKEN_VARIABLE}\`. Polecenie zapyta o niego, więc nie zostanie w historii powłoki.

Windows (PowerShell), na stałe dla Twojego konta:

\`\`\`powershell
${SET_TOKEN.windows}
\`\`\`

macOS i Linux, w terminalu, w którym uruchomisz klienta:

\`\`\`bash
${SET_TOKEN.other}
\`\`\`

Potem uruchom klienta od nowa, w nowym oknie terminala na Windows.

## Claude Code (także zakładka Code w aplikacji Claude)

Wykonaj raz w terminalu:

\`\`\`
${claudeCommand(a)}
\`\`\`

Uruchom Claude Code od nowa i sprawdź połączenie poleceniem \`/mcp\`.

Jeśli \`${SERVER_NAME}\` jest już dodany, na przykład ze starym tokenem, najpierw go usuń: \`${CLAUDE_REMOVE}\`.

Zamiast polecenia możesz zapisać poniższą treść jako \`.mcp.json\` w folderze projektu:

\`\`\`json
${mcpJson(a)}\`\`\`

## Codex CLI

Dopisz do \`~/.codex/config.toml\`:

\`\`\`toml
[mcp_servers.${SERVER_NAME}]
url = "${a.url}"
bearer_token_env_var = "${TOKEN_VARIABLE}"
\`\`\`

## Inny klient MCP

- Transport: Streamable HTTP
- Adres: \`${a.url}\`
- Nagłówek: \`Authorization: Bearer <token>\`

Klient działający w chmurze, na przykład łącznik dodany na claude.ai, nie zobaczy adresu 127.0.0.1.

## Pierwsze pytanie

> ${question}

## Co klient może

${tools}

${
    a.role === "operator"
      ? "Klient sam steruje symulacją. Zmiany w projekcie S7 (wartości startowe, sygnały, wizualizacja) bierzesz lub odrzucasz na pasku u góry okna. Każda zmiana ma wpis w dzienniku audytu. Program drabinkowy nadal tylko proponuje: wgrasz go przyciskiem **Zastosuj** w widoku **MCP (AI)**. Nie sięga do prawdziwego sterownika i nie zmienia projektu w TIA Portal."
      : a.role === "engineer"
        ? "Klient nie wgra programu sam. Propozycja pojawia się w aplikacji w widoku **MCP (AI)**, gdzie widać drabinkę, tagi i mapę Modbus. Zmieni coś dopiero **Zastosuj**, a symulację uruchamiasz przyciskiem ▶ RUN. Uwaga wpisana przy odrzuceniu trafia do AI."
        : "Serwer tylko czyta. Nie ustawi wyjścia, rejestru ani programu."
  }

## Gdy nie działa

| Objaw | Przyczyna |
|---|---|
| Brak połączenia | Aplikacja jest zamknięta, serwer wyłączony albo port jest inny niż w adresie |
| 401 | Zły token, klient usunięty lub po terminie |
| 429 | Za dużo zapytań lub połączeń naraz |
| \`ACCESS_DENIED\` | Tag nie istnieje albo klient nie ma do niego dostępu |
| \`freshness: unknown\` | Symulacja nie pracuje: kliknij ▶ RUN |

W aplikacji pomaga **Testuj połączenie** w widoku MCP (AI).
`;
}
