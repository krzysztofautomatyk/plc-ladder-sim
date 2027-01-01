/** A whole project of TIA Portal as `src-tauri/src/tia/mirror.rs` hands it out. */
import type { S7Note } from "./s7";

export interface MirrorPart {
  id: number;
  name: string;
  call?: string;
  instance?: string;
  card?: number;
  choices?: [string, string][];
  negated?: string[];
  pins?: [name: string, section: string, type: string][];
  reads?: Record<string, string>;
  writes?: Record<string, string[]>;
  open?: string[];
}

export interface MirrorGraph {
  parts: MirrorPart[];
  /** From part and pin to part and pin; part 0 is the power rail. */
  wires: [from: number, fromPin: string, to: number, toPin: string][];
  labels?: string[];
}

export interface MirrorNet {
  title: string;
  comment: string;
  language: string;
  graph?: MirrorGraph;
  text?: string;
}

export interface MirrorMember {
  name: string;
  type: string;
  start?: string;
  comment?: string;
  retain?: boolean;
  setpoint?: boolean;
  /** Not accessible, writable or visible for HMI: `a`, `w`, `v`. */
  no?: string;
  elements?: [string, string][];
  members?: MirrorMember[];
}

export interface MirrorTag {
  name: string;
  type: string;
  address: string;
  comment: string;
  constant?: boolean;
  /** What a tag of a panel is connected to in the PLC, or the tag of an alarm. */
  link?: string;
  /** The connection of a panel, or the kind of an alarm. */
  more?: string;
}

export interface MirrorThing {
  kind: string;
  name: string;
  text?: string;
  x: number;
  y: number;
  width: number;
  height: number;
  back?: string;
  fore?: string;
  size: number;
  /** Corners of a line or polygon. */
  points?: string;
  tags?: string[];
  /** Screens that it opens. */
  opens?: string[];
}

export interface MirrorScreen {
  width: number;
  height: number;
  back: string;
  template: string;
  things: MirrorThing[];
}

export interface MirrorSequence {
  before?: MirrorNet[];
  after?: MirrorNet[];
  steps: { number: number; name: string; init: boolean; actions: [string, string][]; conditions: [string, MirrorGraph][] }[];
  transitions: { number: number; name: string; language: string; graph: MirrorGraph | null }[];
  links: [string, string][];
}

export interface MirrorBody {
  title: string;
  comment: string;
  facts: Record<string, string>;
  sections: { name: string; members: MirrorMember[] }[];
  networks: MirrorNet[];
  tags?: MirrorTag[];
  sequence?: MirrorSequence;
  screen?: MirrorScreen;
}

export type PanelKind = "screen" | "template" | "popup" | "hmitags" | "connection" | "textlist" | "alarms";

export interface MirrorItem {
  id: number;
  kind: "block" | "system" | "type" | "tags" | "watch" | PanelKind;
  name: string;
  group: string;
  class?: string;
  number: number;
  language?: string;
  protected?: boolean;
  /** Changed or made in the application. */
  edited?: boolean;
  /** Made in the application: TIA Portal has no version of it to go back to. */
  made?: boolean;
  error?: string;
  body?: MirrorBody;
  /** What TIA Portal has, for a block that was changed here; only of a block that is asked for. */
  original?: MirrorBody;
}

export interface MirrorNode {
  name: string;
  subnet: string;
  address: string;
  mask: string;
  router: string;
  pnName: string;
}

export interface MirrorHardware {
  name: string;
  type: string;
  typeName?: string;
  position: number;
  class: string;
  builtIn: boolean;
  software?: string;
  addresses?: { io: string; start: number; bits: number }[];
  net?: { type: string; mode: string; nodes: MirrorNode[]; controls: string[]; belongsTo: string[] };
  /** Device and port at the other end of each cable. */
  cables?: [device: string, port: string][];
  /** Parameters by their names in TIA Portal. */
  params?: Record<string, string>;
  channels?: { io: string; number: number; type: string; params: Record<string, string> }[];
  drive?: { name: string; text: string; value: string; unit: string }[];
  items?: MirrorHardware[];
}

export interface MirrorDevice {
  name: string;
  type: string;
  group: string;
  comment: string;
  items: MirrorHardware[];
}

export interface DevicePicture {
  width: number;
  height: number;
  shapes?: {
    k: "rect" | "ellipse" | "line" | "path" | "text";
    x: number;
    y: number;
    w: number;
    h: number;
    fill?: string;
    stroke?: string;
    line?: number;
    d?: string;
    size?: number;
    turn?: number;
  }[];
  /** RGBA in Base64. */
  pixels?: string;
}

export interface MirrorCall {
  from: number;
  /** Counted from 1. */
  network: number;
  /** The box of the call; 0 in STL and SCL. */
  part: number;
  to: number;
  instance?: string;
}

export interface MirrorUse {
  item: number;
  network: number;
  access: "R" | "W" | "RW" | "";
  at: string;
}

export interface MirrorHit {
  kind: string;
  item: number;
  /** Counted from 1; 0 without one. */
  network: number;
  text: string;
  more: string;
}

export interface MirrorPlace {
  item: number;
  network: number;
}

export interface MirrorProblem {
  kind: string;
  text: string;
  more: string;
  places: MirrorPlace[];
}

/** Something that the tools of TIA Portal have found; the list of the import has no rows. */
export interface MirrorTable {
  key: string;
  madeAt: string;
  note?: string;
  head: string[];
  rows: string[][];
  count?: number;
  /** The state that later ones are compared with. */
  base?: { madeAt: string; rows: string[][] };
}

/** One way from this computer to a PLC. */
export interface PlcInterface {
  cpu: string;
  mode: string;
  pc: string;
  number: number;
  target: string;
  addresses: string[];
}

/** What is different from the import before. */
export interface MirrorChanges {
  added: string[];
  changed: string[];
  removed: string[];
}

export interface GsdFacts {
  name: string;
  vendor: string;
  family: string;
  text: string;
  files: string[];
  devices: string[];
}

export interface MirrorIndex {
  name: string;
  path: string;
  readAt: string;
  subnets: { name: string; type: string; ioSystems: { name: string; number: number }[] }[] | null;
  devices: MirrorDevice[] | null;
  cpus: {
    name: string;
    type: string;
    order: string;
    items: MirrorItem[];
    messages: { level: string; path: string; text: string }[] | null;
  }[];
  panels?: { name: string; device: string; items: MirrorItem[] }[];
  /** That of the project first; imports from before have none. */
  languages?: string[];
  tables?: MirrorTable[];
}

/** A block as the editor hands it over; without an id it is a new one. */
export interface BlockDraft {
  id: number | null;
  cpu: number;
  kind: string;
  name: string;
  group: string;
  class: string;
  number: number;
  language: string;
  body: MirrorBody;
}

export interface EditedBlock {
  archived: { id: string; mirror: MirrorIndex };
  item: number;
  /** What the simulator does not understand in the block. */
  notes: S7Note[];
}

export interface EditedBlocks extends Pick<EditedBlock, "archived" | "notes"> {
  items: number[];
}

// ---------------------------------------------------------------------------
// Instructions of LAD and FBD
// ---------------------------------------------------------------------------
