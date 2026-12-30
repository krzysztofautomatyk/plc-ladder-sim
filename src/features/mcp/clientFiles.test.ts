import { describe, expect, it } from "vitest";
import {
  claudeCommand,
  mcpJson,
  scopeText,
  type ClientAccess,
} from "./clientFiles";
import { instruction } from "./instruction";

const access = (over: Partial<ClientAccess> = {}): ClientAccess => ({
  id: "claude",
  role: "viewer",
  tags: ["*"],
  expiresAt: "2027-03-27T10:00:00Z",
  url: "http://127.0.0.1:5031/mcp",
  token: "plc_secret",
  ...over,
});

describe("files for an MCP client", () => {
  it("gives the command that Claude Code takes", () => {
    expect(claudeCommand(access())).toBe(
      'claude mcp add --transport http --scope user plc-sim http://127.0.0.1:5031/mcp --header \'Authorization: Bearer ${PLC_SIM_TOKEN}\'',
    );
  });

  it("gives a configuration that parses", () => {
    expect(JSON.parse(mcpJson(access()))).toEqual({
      mcpServers: {
        "plc-sim": {
          type: "http",
          url: "http://127.0.0.1:5031/mcp",
          headers: { Authorization: "Bearer ${PLC_SIM_TOKEN}" },
        },
      },
    });
  });

  it("holds the same command and file in the instruction, and the token nowhere", () => {
    const text = instruction(access());
    expect(text).toContain("SetEnvironmentVariable(\"PLC_SIM_TOKEN\"");
    expect(text).toContain(claudeCommand(access()));
    expect(text).toContain(mcpJson(access()));
    expect(text).toContain("ważny do: 2027-03-27");
    expect(text).not.toContain("plc_secret");
  });

  it("names only the tool that a health client has", () => {
    const text = instruction(access({ role: "health", tags: [] }));
    expect(text).toContain("get_data_health");
    expect(text).not.toContain("read_tag_values");
  });

  it("says what the access covers", () => {
    expect(scopeText(access())).toBe("wszystkie tagi");
    expect(scopeText(access({ tags: ["a", "b"] }))).toBe("wybrane tagi (2)");
    expect(scopeText(access({ role: "health" }))).toBe("tylko stan symulatora");
  });

  it("gives control of the simulation to an operator only", () => {
    const text = (role: ClientAccess["role"]) => instruction(access({ role }));
    expect(text("operator")).toContain("s7_write_values");
    expect(text("operator")).toContain("s7_read_item");
    expect(text("operator")).toContain("może sterować symulacją");
    expect(text("engineer")).toContain("s7_read_item");
    expect(text("engineer")).toContain("może czytać cały projekt");
    expect(text("engineer")).not.toContain("s7_write_values");
    expect(text("viewer")).not.toContain("s7_");
    expect(scopeText(access({ role: "operator" }))).toBe("pełny (także sterowanie symulacją)");
  });
});
