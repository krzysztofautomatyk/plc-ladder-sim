/** Facts about the imported devices: what they are, their addresses and their cables. */
import type { IconName } from "../../shared/components/Icon.svelte";
import type { MirrorDevice, MirrorHardware, MirrorNode } from "./types";

export interface DeviceFacts {
  device: MirrorDevice;
  name: string;
  /** Type of the head module, for example `CPU 1517F-3 PN/DP`. */
  model: string;
  order: string;
  kind: "plc" | "hmi" | "drive" | "switch" | "io" | "pc" | "other";
  nodes: MirrorNode[];
  /** `controller` of these IO systems, or `device` of them. */
  controls: string[];
  belongsTo: string[];
  cables: { port: string; device: string; to: string }[];
}

export const KINDS: Record<DeviceFacts["kind"], { icon: IconName; name: string }> = {
  plc: { icon: "cpu", name: "Sterownik" },
  hmi: { icon: "monitor", name: "Panel HMI" },
  pc: { icon: "monitor", name: "Stacja PC" },
  drive: { icon: "zap", name: "Napęd" },
  switch: { icon: "swap", name: "Switch" },
  io: { icon: "layers", name: "Stacja I/O" },
  other: { icon: "grid", name: "Urządzenie" },
};

export function* parts(items: MirrorHardware[] | undefined, depth = 0): Generator<{ item: MirrorHardware; depth: number }> {
  for (const item of items ?? []) {
    yield { item, depth };
    yield* parts(item.items, depth + 1);
  }
}

/** `6ES7 517-3FP00-0AB0/V2.9` out of `OrderNumber:…`. */
export const orderOf = (type: string) => (type.startsWith("OrderNumber:") ? type.slice(12) : "");
/** Some names of TIA Portal are keys of texts that it did not find. */
const clean = (text: string | undefined) => (text && !/^\[.*\]$/.test(text) ? text.trim() : "");

function kindOf(device: MirrorDevice, all: MirrorHardware[], order: string): DeviceFacts["kind"] {
  const software = all.map((i) => i.software ?? "").join(" ");
  if (software.includes("PlcSoftware")) return "plc";
  if (device.type.includes("PC")) return "pc";
  if (/Hmi/i.test(software)) return "hmi";
  if (/G1[12]0|S1[12]0|S210|S200|Sinamics/i.test(device.type) || order.startsWith("6SL")) return "drive";
  if (/Scalance/i.test(device.type) || order.startsWith("6GK")) return "switch";
  if (/ET200|S7[-_]?1[25]00/i.test(device.type) || order.startsWith("6ES7")) return "io";
  return "other";
}

export function deviceFacts(device: MirrorDevice): DeviceFacts {
  const all = [...parts(device.items)].map((p) => p.item);
  // The head module: the CPU or the one that has the network, and never the rail.
  const heads = device.items.filter((i) => !/Rack|590-1|_0$/.test(`${i.type} ${i.name}`));
  const inNet = (i: MirrorHardware) => [...parts([i])].some((p) => p.item.net);
  const head = heads.find((i) => i.class === "CPU") ?? heads.find((i) => i.class === "HM") ?? heads.find(inNet) ?? heads[0] ?? device.items[0];
  const order = orderOf(head?.type ?? "");
  const nets = all.flatMap((i) => (i.net ? [i.net] : []));
  return {
    device,
    // The station of a CPU has a name of its own that nobody knows.
    name: device.name,
    model: clean(head?.typeName) || order || device.type,
    order,
    kind: kindOf(device, all, order),
    // The one that is connected comes first: its address is what one looks for.
    nodes: nets.flatMap((n) => n.nodes).sort((a, b) => Number(!!b.subnet) - Number(!!a.subnet)),
    controls: [...new Set(nets.flatMap((n) => n.controls))],
    belongsTo: [...new Set(nets.flatMap((n) => n.belongsTo))],
    cables: all.flatMap((i) => (i.cables ?? []).map(([to, port]) => ({ port: i.name, device: to, to: port }))),
  };
}

export interface TopologyNode {
  facts: DeviceFacts;
  x: number;
  y: number;
}

export interface TopologyEdge {
  from: TopologyNode;
  to: TopologyNode;
  ports: string;
  /** Closes a ring, so it is not a part of the tree. */
  extra: boolean;
}

export const BOX = { width: 178, height: 46, dx: 226, dy: 58 };

/** The cables as a tree from the controller to the right; what has no cable is left out. */
export function topology(devices: DeviceFacts[]): { nodes: TopologyNode[]; edges: TopologyEdge[]; alone: DeviceFacts[]; width: number; height: number } {
  const byName = new Map(devices.map((d) => [d.name, d]));
  const next = new Map<string, Map<string, string>>();
  for (const d of devices) {
    for (const c of d.cables) {
      if (!byName.has(c.device) || c.device === d.name) continue;
      if (!next.has(d.name)) next.set(d.name, new Map());
      if (!next.has(c.device)) next.set(c.device, new Map());
      next.get(d.name)!.set(c.device, `${c.port} – ${c.to}`);
      if (!next.get(c.device)!.has(d.name)) next.get(c.device)!.set(d.name, `${c.to} – ${c.port}`);
    }
  }
  const places = new Map<string, TopologyNode>();
  const edges: TopologyEdge[] = [];
  let row = 0;
  let deepest = 0;
  const order = [...next.keys()].sort(
    (a, b) => Number(byName.get(b)!.kind === "plc") - Number(byName.get(a)!.kind === "plc") || next.get(b)!.size - next.get(a)!.size,
  );
  for (const root of order) {
    if (places.has(root)) continue;
    // Breadth first, so that each device hangs on the shortest way.
    const children = new Map<string, string[]>([[root, []]]);
    const queue = [root];
    for (const at of queue) {
      for (const to of next.get(at)!.keys()) {
        if (children.has(to)) continue;
        children.set(to, []);
        children.get(at)!.push(to);
        queue.push(to);
      }
    }
    const put = (name: string, depth: number): TopologyNode => {
      deepest = Math.max(deepest, depth);
      const node: TopologyNode = { facts: byName.get(name)!, x: depth * BOX.dx, y: 0 };
      places.set(name, node);
      const inner = children.get(name)!.map((c) => put(c, depth + 1));
      node.y = inner.length ? (inner[0]!.y + inner.at(-1)!.y) / 2 : row++ * BOX.dy;
      for (const to of inner) edges.push({ from: node, to, ports: next.get(name)!.get(to.facts.name)!, extra: false });
      return node;
    };
    put(root, 0);
    const tree = new Set(edges.map((e) => [e.from.facts.name, e.to.facts.name].sort().join("\n")));
    for (const name of children.keys()) {
      for (const [to, ports] of next.get(name)!) {
        const key = [name, to].sort().join("\n");
        if (tree.has(key)) continue;
        tree.add(key);
        edges.push({ from: places.get(name)!, to: places.get(to)!, ports, extra: true });
      }
    }
  }
  return {
    nodes: [...places.values()],
    edges,
    alone: devices.filter((d) => !places.has(d.name)),
    width: deepest * BOX.dx + BOX.width,
    height: Math.max(1, row) * BOX.dy,
  };
}

/** `%IB0…3` for a range of inputs or outputs. */
export function addressText(a: { io: string; start: number; bits: number }): string {
  if (a.start < 0 || !a.bits) return "";
  const letter = a.io === "Input" ? "I" : a.io === "Output" ? "Q" : a.io;
  const last = a.start + Math.ceil(a.bits / 8) - 1;
  return last > a.start ? `${letter} ${a.start}…${last}` : `${letter} ${a.start}`;
}
