/** Asks where the value of a variable comes from; the answer is in `WhyDialog.svelte`. */
import type { S7Missing, S7Reading } from "../../shared/types/s7";

class Why {
  asked = $state.raw<S7Missing | null>(null);

  /** For a bit the question is what it takes to have the other value. */
  ask(name: string, now: S7Reading) {
    const wanted = now.type !== "Bool" ? "" : now.value === "TRUE" ? "FALSE" : "TRUE";
    this.asked = { name, value: now.value, wanted, choice: false };
  }
  close = () => (this.asked = null);
}
export const why = new Why();
