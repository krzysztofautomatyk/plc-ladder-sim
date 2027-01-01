/** Projects on GitHub; mirrors `src-tauri/src/github`. */
import type { MirrorItem } from "./mirror";

export type GithubKind = "added" | "removed" | "changed";
export type GithubArea = "program" | "block" | "tag" | "watch" | "modbus" | "memory" | "import" | "project";
export type GithubSide = "ours" | "theirs";

export interface GithubAccount {
  id: number;
  login: string;
  name: string | null;
}

/** One network as text, before and after. */
export interface GithubNetwork {
  number: number;
  kind: GithubKind;
  before: string;
  after: string;
}

export interface GithubChange {
  area: GithubArea;
  kind: GithubKind;
  /** Of a program, tag or table; elsewhere the name of the field. */
  name: string;
  networks: GithubNetwork[];
}

export interface GithubVersion {
  id: string;
  title: string;
  text: string;
  author: string;
  at: string;
  merge: boolean;
  /** The version before it; of a join the side that was here. */
  parent: string | null;
  /** Not on GitHub yet. */
  unsent: boolean;
  /** On GitHub, but not taken over yet. */
  incoming: boolean;
}

/** A branch on GitHub, as it was when it was last looked at. */
export interface GithubBranch {
  name: string;
  /** The one that this project is sent to. */
  own: boolean;
  last: GithubVersion;
}

/** One side of a comparison. */
export type GithubPoint = { kind: "now" } | { kind: "version"; id: string } | { kind: "nothing" };

/** A block, data type or table of an S7 program that is not the same on both sides. */
export interface GithubBlock {
  kind: GithubKind;
  name: string;
  before: MirrorItem | null;
  after: MirrorItem | null;
}

export interface GithubCompared {
  before: unknown;
  after: unknown;
  changes: GithubChange[];
  blocks: GithubBlock[];
}

export interface GithubLink {
  full_name: string;
  branch: string;
  /** The project file in the repository, with its folders. */
  file: string;
  changes: GithubChange[];
  ahead: number;
  behind: number;
  last: GithubVersion | null;
  /** The older version that is open, with edits or without. */
  visited: GithubVersion | null;
  /** Something was changed since it was opened. */
  edited: boolean;
  import_missing: boolean;
}

export interface GithubStatus {
  account: GithubAccount | null;
  /** Whether signing in through the browser, and with GitHub CLI, is possible. */
  browser: boolean;
  tool: boolean;
  /** The token could not be kept: signing in ends with the application. */
  fleeting?: boolean;
  link: GithubLink | null;
}

export interface GithubRepository {
  full_name: string;
  private: boolean;
  description: string | null;
  pushed_at: string | null;
}

/** What a repository has on the first level of its main branch. */
export type GithubHolds = "project" | "other" | "empty";

/** A project file in a repository. */
export interface GithubSpot {
  branch: string;
  file: string;
  /** The last version of the branch. */
  title: string;
  at: string;
}

export type GithubArrival =
  | { kind: "ready"; project: GithubProject; spot: GithubSpot }
  | { kind: "choose"; main: string; spots: GithubSpot[] }
  | { kind: "nothing"; main: string; branches: string[] };

export interface GithubProject {
  json: string;
  id: string;
  name: string;
  /** This project has a history on this computer already. */
  linked: boolean;
  import_problem: string | null;
}

export interface GithubConflict {
  key: string;
  area: GithubArea;
  name: string;
  ours: GithubKind;
  theirs: GithubKind;
}

export type GithubPulled =
  | { kind: "up_to_date" }
  | {
      kind: "conflicts";
      /** The version on GitHub that the questions are about. */
      there: string;
      conflicts: GithubConflict[];
    }
  | { kind: "ready"; version: string; project: GithubProject; renamed: string[] };

export type GithubPage =
  | { kind: "project"; project: string }
  | { kind: "version"; project: string; version: string }
  | { kind: "new_token" }
  | { kind: "device" };
