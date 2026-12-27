/**
 * What the user takes to an MCP client: commands, a configuration file and an
 * instruction. Pure text; the token is only here while the user has it on screen.
 */
import type { McpRole } from "../../shared/lib/types";

export const SERVER_NAME = "plc-sim";
/** Stands in the files of a client whose token is no longer known. */
export const TOKEN_PLACEHOLDER = "WKLEJ_TUTAJ_TOKEN";

const ENGINEERING = [
  "- `get_engineering_guide`, `get_project`: opis języka i bieżący projekt",
  "- `check_project`: kompilacja i kontrola bez wgrywania",
  "- `test_program`: próba w osobnym symulatorze, w czasie wirtualnym",
  "- `submit_proposal`, `get_proposal`: propozycja do Twojej oceny i jej wynik",
];

export interface ClientAccess {
  id: string;
  role: McpRole;
  tags: string[];
  expiresAt: string;
  url: string;
  token: string | null;
}

const tokenOf = (a: ClientAccess) => a.token ?? TOKEN_PLACEHOLDER;

export function claudeCommand(a: ClientAccess): string {
  return `claude mcp add --transport http --scope user ${SERVER_NAME} ${a.url} --header "Authorization: Bearer ${tokenOf(a)}"`;
}

/** Claude Code refuses to add a name twice, so a new token needs this first. */
export const CLAUDE_REMOVE = `claude mcp remove --scope user ${SERVER_NAME}`;

/** `.mcp.json` in the format of Claude Code. */
export function mcpJson(a: ClientAccess): string {
  const server = {
    type: "http",
    url: a.url,
    headers: { Authorization: `Bearer ${tokenOf(a)}` },
  };
  return JSON.stringify({ mcpServers: { [SERVER_NAME]: server } }, null, 2) + "\n";
}

export const scopeText = (a: Pick<ClientAccess, "role" | "tags">): string => {
  if (a.role === "health") return "tylko stan symulatora";
  if (a.role === "engineer") return "programowanie (za zgodą użytkownika)";
  return a.tags.includes("*") ? "wszystkie tagi" : `wybrane tagi (${a.tags.length})`;
};

export function instruction(a: ClientAccess): string {
  const secret = a.token
    ? "> **Ten plik zawiera token.** Kto go ma, może czytać tagi. Nie wysyłaj go i nie dodawaj do repozytorium. Usuń go po konfiguracji."
    : `> Token pokazuje się tylko raz, przy tworzeniu klienta. Wstaw go zamiast \`${TOKEN_PLACEHOLDER}\`. Jeśli go nie masz, usuń klienta w aplikacji i dodaj go od nowa.`;
  const tools =
    a.role === "health"
      ? "- `get_data_health`: czy symulator pracuje i jak stare są dane"
      : [
          "- `list_assets`: dostępny zasób i liczba tagów",
          "- `describe_tags`: nazwy, adresy i typy tagów",
          "- `read_tag_values`: wartości od 1 do 100 tagów z jednego skanu",
          "- `get_data_health`: czy symulator pracuje i jak stare są dane",
          ...(a.role === "engineer" ? ENGINEERING : []),
        ].join("\n");
  const question =
    a.role === "health"
      ? "Sprawdź przez plc-sim, czy symulator PLC pracuje."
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

Ustaw zmienną środowiskową \`PLC_SIM_TOKEN\` na \`${tokenOf(a)}\` i dopisz do \`~/.codex/config.toml\`:

\`\`\`toml
[mcp_servers.${SERVER_NAME}]
url = "${a.url}"
bearer_token_env_var = "PLC_SIM_TOKEN"
\`\`\`

## Inny klient MCP

- Transport: Streamable HTTP
- Adres: \`${a.url}\`
- Nagłówek: \`Authorization: Bearer ${tokenOf(a)}\`

Klient działający w chmurze, na przykład łącznik dodany na claude.ai, nie zobaczy adresu 127.0.0.1.

## Pierwsze pytanie

> ${question}

## Co klient może

${tools}

${
    a.role === "engineer"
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
