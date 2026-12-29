/** The MCP server, its clients and their proposals. */
import type { ProjectParts } from "./project";

export type McpRole = "viewer" | "engineer" | "operator" | "health";

export interface McpClient {
  id: string;
  role: McpRole;
  /** Tag ids, or `*` for all. */
  tags: string[];
  expires_at: string;
  expired: boolean;
}

export interface McpStatus {
  running: boolean;
  port: number;
  url: string;
  last_error: string;
  /** Kept in a file named by the environment; the window cannot change it. */
  read_only: boolean;
  config_path: string | null;
  clients: McpClient[];
  /** Newest first. */
  recent: { at: string; client: string | null; target: string; outcome: string }[];
  calls: number;
  refusals: number;
  /** Proposals that wait for the user. */
  waiting: number;
  /** Changes with every change of the proposals. */
  revision: number;
  /** A client has changed the imported project: `to` takes the place of each of `from`. */
  import: { from: string[]; to: string } | null;
  /** The import whose program is in the simulated S7 CPU; empty without one. */
  simulated: string;
  /** Projects with a simulation setup or a visualization of a client that waits, and its revision. */
  scenes?: [project: string, revision: string][];
}

/** `claim` and `release` stand around the loading of a proposal. */
export type McpDecision = "claim" | "release" | "applied" | "reject";

export interface McpProposal extends ProjectParts {
  id: string;
  client: string;
  at: string;
  state: "pending" | "applying" | "applied" | "rejected" | "superseded";
  note: string;
  title: string;
  summary: string;
  warnings: { at: string; message: string }[];
  /** The networks as text, with the names of the tags. */
  networks: string[];
  /** Program in the PLC when the proposal came. */
  base_hash: string;
}

export interface McpCheck {
  id: "clients" | "tags" | "engine" | "server" | "door" | "login" | "tools" | "read";
  state: "ok" | "warn" | "fail" | "skipped";
  detail: string;
}
