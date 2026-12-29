/** Order and pins of the editor tabs, kept for each project on this computer. */
export interface TabState {
  /** Keys in the order that the user gave them. */
  order: string[];
  pinned: string[];
}

const STORE = "plc-sim-tabs";
const PROJECTS = 30;

/** Pinned tabs stand first, then those that were moved; new ones come at the end. */
export function arrange<T extends { key: string }>(tabs: T[], state: TabState): T[] {
  const rank = (tab: T, at: number) => {
    const known = state.order.indexOf(tab.key);
    return [state.pinned.includes(tab.key) ? 0 : 1, known < 0 ? state.order.length + at : known] as const;
  };
  return tabs
    .map((tab, at) => ({ tab, rank: rank(tab, at) }))
    .sort((a, b) => a.rank[0] - b.rank[0] || a.rank[1] - b.rank[1])
    .map(({ tab }) => tab);
}

/** The shown order with `key` in front of or behind `target`. */
export function moved(keys: string[], key: string, target: string, behind: boolean): string[] {
  if (key === target || !keys.includes(key)) return keys;
  const rest = keys.filter((k) => k !== key);
  const at = rest.indexOf(target);
  if (at < 0) return keys;
  rest.splice(at + (behind ? 1 : 0), 0, key);
  return rest;
}

function read(): Record<string, TabState> {
  try {
    const all: unknown = JSON.parse(localStorage.getItem(STORE) ?? "{}");
    return all && typeof all === "object" ? (all as Record<string, TabState>) : {};
  } catch {
    return {};
  }
}

class TabOrder {
  private project = "";
  private state = $state.raw<TabState>({ order: [], pinned: [] });

  open(project: string) {
    if (project === this.project) return;
    this.project = project;
    const known = typeof localStorage === "undefined" ? undefined : read()[project];
    this.state = { order: known?.order ?? [], pinned: known?.pinned ?? [] };
  }

  private set(state: TabState) {
    this.state = state;
    if (typeof localStorage === "undefined" || !this.project) return;
    const others = Object.entries(read()).filter(([id]) => id !== this.project).slice(-PROJECTS);
    try {
      localStorage.setItem(STORE, JSON.stringify(Object.fromEntries([...others, [this.project, state]])));
    } catch {
      // The order is a comfort; without room for it the tabs still work.
    }
  }

  sort<T extends { key: string }>(tabs: T[]): T[] {
    return arrange(tabs, this.state);
  }

  isPinned(key: string): boolean {
    return this.state.pinned.includes(key);
  }

  pin(key: string, on: boolean) {
    const pinned = this.state.pinned.filter((k) => k !== key);
    this.set({ ...this.state, pinned: on ? [...pinned, key] : pinned });
  }

  /** A tab that is put among the pinned ones is pinned, and the other way round. */
  move(shown: string[], key: string, target: string, behind: boolean) {
    this.set({ order: moved(shown, key, target, behind), pinned: this.state.pinned });
    if (key !== target && this.isPinned(key) !== this.isPinned(target)) this.pin(key, this.isPinned(target));
  }
}

export const tabOrder = new TabOrder();
