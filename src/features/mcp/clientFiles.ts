/**
 * What the user takes to an MCP client: commands and a configuration file; the instruction is in
 * `instruction/`. Pure text without the token: files are kept in the folder of downloads and commands in the
 * history of the shell, so both name the variable that holds it.
 */
import { t } from "../../shared/i18n/index.svelte";
import type { McpRole } from "../../shared/types";

export const SERVER_NAME = "plc-sim";
/** The environment variable with the token. */
export const TOKEN_VARIABLE = "PLC_SIM_TOKEN";

/** They ask for the token, so that it stands in no history. */
export const SET_TOKEN = {
  windows: `[Environment]::SetEnvironmentVariable("${TOKEN_VARIABLE}", (Read-Host "Token"), "User")`,
  other: `read -rs ${TOKEN_VARIABLE} && export ${TOKEN_VARIABLE}`,
};

/** Both read and test everything; only an operator changes the simulation. */
export const programs = (role: McpRole) => role === "engineer" || role === "operator";

export interface ClientAccess {
  id: string;
  role: McpRole;
  tags: string[];
  expiresAt: string;
  url: string;
  token: string | null;
}

/** In single quotes, so that Claude Code puts the token in and not the shell. */
export function claudeCommand(a: ClientAccess): string {
  return `claude mcp add --transport http --scope user ${SERVER_NAME} ${a.url} --header 'Authorization: Bearer \${${TOKEN_VARIABLE}}'`;
}

/** Claude Code refuses to add a name twice, so a new token needs this first. */
export const CLAUDE_REMOVE = `claude mcp remove --scope user ${SERVER_NAME}`;

/** `.mcp.json` in the format of Claude Code. */
export function mcpJson(a: ClientAccess): string {
  const server = {
    type: "http",
    url: a.url,
    headers: { Authorization: `Bearer \${${TOKEN_VARIABLE}}` },
  };
  return JSON.stringify({ mcpServers: { [SERVER_NAME]: server } }, null, 2) + "\n";
}

export const scopeText = (a: Pick<ClientAccess, "role" | "tags">): string => {
  if (a.role === "health") return t("tylko stan symulatora");
  if (a.role === "engineer") return t("programowanie (za zgodą użytkownika)");
  if (a.role === "operator") return t("pełny (także sterowanie symulacją)");
  return a.tags.includes("*") ? t("wszystkie tagi") : t("wybrane tagi ({0})", a.tags.length);
};
