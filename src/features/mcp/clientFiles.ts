/**
 * What the user takes to an MCP client: commands and a configuration file; the instruction is in
 * `instruction/`. Pure text; the token is only here while the user has it on screen.
 */
import { t } from "../../shared/i18n/index.svelte";
import type { McpRole } from "../../shared/types";

export const SERVER_NAME = "plc-sim";
/** Stands in the files of a client whose token is no longer known. */
export const TOKEN_PLACEHOLDER = "WKLEJ_TUTAJ_TOKEN";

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

export const tokenOf = (a: ClientAccess) => a.token ?? TOKEN_PLACEHOLDER;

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
  if (a.role === "health") return t("tylko stan symulatora");
  if (a.role === "engineer") return t("programowanie (za zgodą użytkownika)");
  if (a.role === "operator") return t("pełny (także sterowanie symulacją)");
  return a.tags.includes("*") ? t("wszystkie tagi") : t("wybrane tagi ({0})", a.tags.length);
};
