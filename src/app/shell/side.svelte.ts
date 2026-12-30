/** What the panel at the right side shows: the instructions of the block that is written, or Watch / Force. */
import { onTop } from "../../features/step7/desk/desk.svelte";
import { plc } from "../../shared/stores/plc.svelte";

export type SideTab = "instructions" | "watch";
const STORE = "plc-sim-instructions";

function readHidden(): boolean {
  try {
    return localStorage.getItem(STORE) === "hidden";
  } catch {
    return false;
  }
}

class Side {
  /** Chosen by hand; it counts as long as this block is open. */
  private chosen = $state.raw<{ of: unknown; tab: SideTab } | null>(null);
  private hidden = $state(readHidden());

  /** Only a block in LAD, FBD or GRAPH takes instructions from a list. */
  readonly card = $derived(onTop.card);
  readonly tabs = $derived<SideTab[]>([...(this.card && !this.hidden ? (["instructions"] as const) : []), ...(plc.watchDock === "docked" ? (["watch"] as const) : [])]);
  readonly tab = $derived<SideTab | undefined>(this.chosen && this.chosen.of === this.card?.desk && this.tabs.includes(this.chosen.tab) ? this.chosen.tab : this.tabs[0]);

  show(tab: SideTab) {
    this.chosen = { of: this.card?.desk, tab };
  }
  /** The cross of the panel closes what it shows. */
  close() {
    if (this.tab === "instructions") this.setInstructions(false);
    else plc.setWatchDock("hidden");
  }
  setInstructions(open: boolean) {
    this.hidden = !open;
    if (open) this.show("instructions");
    try {
      localStorage.setItem(STORE, open ? "shown" : "hidden");
    } catch {
      // It holds until the window closes.
    }
  }
  /** The eye at the top: a panel behind the instructions comes to the front first. */
  toggleWatch() {
    if (plc.watchDock === "docked" && this.tab !== "watch") return this.show("watch");
    plc.toggleWatchPanel();
    if (plc.watchDock === "docked") this.show("watch");
  }
}
export const side = new Side();
// The bar of a block can only ask for its list; the panel belongs to the window.
onTop.showWatch = () => side.show("watch");
onTop.toggleCard = () => side.setInstructions(side.tab !== "instructions");
