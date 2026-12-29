/** Networks that were copied, for any block of any project that is open later. */
import type { MirrorNet } from "../../../shared/types/mirror";

class NetClip {
  private nets = $state.raw<MirrorNet[]>([]);
  get has(): boolean {
    return this.nets.length > 0;
  }
  copy(nets: MirrorNet[]) {
    this.nets = structuredClone(nets.map((n) => $state.snapshot(n) as MirrorNet));
  }
  paste = (): MirrorNet[] => structuredClone(this.nets);
}

export const netClip = new NetClip();
