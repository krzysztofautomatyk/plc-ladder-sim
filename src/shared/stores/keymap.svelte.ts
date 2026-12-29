/** The shortcuts of the user, kept on this computer, for each system apart. */
import { combosOf, commandFor, comboOf, readChanges, writeCombo, type Changes, type CommandId } from "../lib/keymap";
import { OS, type Os } from "../lib/keys";

const STORE = "plc-sim-shortcuts";
export const SYSTEMS: readonly Os[] = ["mac", "windows", "linux"];

function read(): Record<Os, Changes> {
  let saved: Partial<Record<Os, unknown>> = {};
  try {
    saved = (JSON.parse(localStorage.getItem(STORE) ?? "{}") as typeof saved | null) ?? {};
  } catch {
    // Without a readable choice the defaults hold.
  }
  return {
    mac: readChanges(saved.mac, "mac"),
    windows: readChanges(saved.windows, "windows"),
    linux: readChanges(saved.linux, "linux"),
  };
}

class Keymap {
  private changes = $state.raw(read());

  private put(os: Os, changes: Changes) {
    this.changes = { ...this.changes, [os]: changes };
    try {
      localStorage.setItem(STORE, JSON.stringify(this.changes));
    } catch {
      // Without room for it the choice holds until the end.
    }
  }

  /** As it is written on the system; empty when the command has none. */
  hint(id: CommandId, os: Os = OS): string {
    const [first] = combosOf(id, os, this.changes[os]);
    return first ? writeCombo(first, os) : "";
  }

  /** The command of the pressed keys on this computer. */
  pressed(e: KeyboardEvent): CommandId | null {
    const combo = comboOf(e);
    return combo ? commandFor(combo, OS, this.changes[OS]) : null;
  }

  owner(combo: string, os: Os): CommandId | null {
    return commandFor(combo, os, this.changes[os]);
  }
  changed(id: CommandId, os: Os): boolean {
    return this.changes[os][id] !== undefined;
  }
  anyChanged(os: Os): boolean {
    return Object.keys(this.changes[os]).length > 0;
  }

  /** An empty text takes the shortcut away. */
  set(id: CommandId, combo: string, os: Os) {
    this.put(os, { ...this.changes[os], [id]: combo });
  }
  restore(id: CommandId, os: Os) {
    const { [id]: _, ...rest } = this.changes[os];
    this.put(os, rest);
  }
  restoreAll(os: Os) {
    this.put(os, {});
  }
}

export const keymap = new Keymap();
