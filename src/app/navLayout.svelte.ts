/** Width of the project navigator and its folded lists, kept on this computer. */
const STORE = "plc-sim-navigator";
export const NARROWEST = 180;
/** What stays for the editor when the navigator is as wide as it can be. */
const REST = 240;

interface State {
  /** 0 is the width of the style sheet. */
  width: number;
  /** Lists of projects shown; null as long as the user has not chosen. */
  lists: boolean | null;
}

function read(): State {
  try {
    const known = JSON.parse(localStorage.getItem(STORE) ?? "{}") as Partial<State>;
    const width = Number(known.width);
    return { width: Number.isFinite(width) ? width : 0, lists: typeof known.lists === "boolean" ? known.lists : null };
  } catch {
    return { width: 0, lists: null };
  }
}

export const fitting = (width: number, window: number) => Math.round(Math.max(NARROWEST, Math.min(width, Math.max(NARROWEST, window - REST))));

class NavLayout {
  private state = $state.raw<State>(read());

  get width() {
    return this.state.width;
  }
  get lists() {
    return this.state.lists;
  }

  set(change: Partial<State>) {
    this.state = { ...this.state, ...change };
    try {
      localStorage.setItem(STORE, JSON.stringify(this.state));
    } catch {
      // Without room for it the width holds until the end.
    }
  }

  resize(width: number, window: number) {
    this.set({ width: fitting(width, window) });
  }

  /** As wide as it goes, and back. */
  toggleWide(window: number) {
    this.set({ width: this.state.width > window / 2 ? 0 : fitting(window, window) });
  }
}

export const navLayout = new NavLayout();
