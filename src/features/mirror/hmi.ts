/** How the tags of a panel are connected to the program. */
const plain = /^[\p{L}_][\p{L}\d_]*$/u;

/** `"DB".Member[1]` for `DB.Member[1]`, as the program writes it. */
export function operandOf(link: string): string {
  if (!link) return "";
  const parts = link.match(/"[^"]*"(?:\[[^\]]*\])?|[^."]+/g) ?? [];
  return parts
    .map((part, i) => {
      const [, name, index] = part.match(/^"?([^"[]*)"?(\[.*\])?$/) ?? [];
      if (name === undefined) return part;
      return (i === 0 || !plain.test(name) ? `"${name}"` : name) + (index ?? "");
    })
    .join(".");
}

/** The bit that raises an alarm: `"DB".Word.%X3`. Bit 0 is the lowest one of the word. */
export function alarmBit(link: string, bit: string): string {
  const operand = operandOf(link);
  return operand && /^\d+$/.test(bit) ? `${operand}.%X${bit}` : operand;
}
