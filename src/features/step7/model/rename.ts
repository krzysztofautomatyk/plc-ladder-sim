/** A new name for something of the interface, in all the code of the block. */
import type { MirrorBody, MirrorGraph } from "../../../shared/types/mirror";
import { renameLocal } from "../text/textEdit";

export function renameIn(body: MirrorBody, old: string, name: string): MirrorBody {
  if (!old || !name || old === name) return body;
  const text = (one: string) => (one.includes("#") ? renameLocal(one, old, name) : one);
  const graph = (g: MirrorGraph): MirrorGraph => ({
    ...g,
    parts: g.parts.map((p) => ({
      ...p,
      ...(p.instance ? { instance: text(p.instance) } : {}),
      ...(p.reads ? { reads: Object.fromEntries(Object.entries(p.reads).map(([k, v]) => [k, text(v)])) } : {}),
      ...(p.writes ? { writes: Object.fromEntries(Object.entries(p.writes).map(([k, v]) => [k, v.map(text)])) } : {}),
    })),
  });
  const q = body.sequence;
  return {
    ...body,
    networks: body.networks.map((n) => ({ ...n, ...(n.graph ? { graph: graph(n.graph) } : {}), ...(n.text !== undefined ? { text: text(n.text) } : {}) })),
    ...(q
      ? {
          sequence: {
            ...q,
            ...(q.before ? { before: q.before.map((n) => ({ ...n, ...(n.graph ? { graph: graph(n.graph) } : {}) })) } : {}),
            ...(q.after ? { after: q.after.map((n) => ({ ...n, ...(n.graph ? { graph: graph(n.graph) } : {}) })) } : {}),
            steps: q.steps.map((s) => ({ ...s, actions: s.actions.map(([h, a]): [string, string] => [h, text(a)]), conditions: s.conditions.map(([k, g]): [string, MirrorGraph] => [k, graph(g)]) })),
            transitions: q.transitions.map((t) => ({ ...t, ...(t.graph ? { graph: graph(t.graph) } : {}) })),
          },
        }
      : {}),
  };
}
