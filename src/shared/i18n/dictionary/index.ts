/**
 * The dictionary of the window, one file for each area. The text in the code is the key; see `../README.md`.
 * `dictionary.test.ts` fails when a text of the code is missing here.
 */
import * as shell from "./shell";
import * as project from "./project";
import * as ladder from "./ladder";
import * as exercises from "./exercises";
import * as watch from "./watch";
import * as memory from "./memory";
import * as modbus from "./modbus";
import * as mcp from "./mcp";
import * as siemens from "./siemens";
import * as step7 from "./step7";
import * as sim7 from "./sim7";
import * as hmi from "./hmi";
import * as tia from "./tia";
import * as mirror from "./mirror";
import * as github from "./github";

type Book = Record<string, string>;
export const areas: Record<string, { english?: Book; polish?: Book }> = {
  shell,
  project,
  ladder,
  exercises,
  watch,
  memory,
  modbus,
  mcp,
  siemens,
  step7,
  sim7,
  hmi,
  tia,
  mirror,
  github,
};

const join = (side: "english" | "polish"): Book => Object.assign({}, ...Object.values(areas).map((area) => area[side]));

/** Polish text of the code → English. */
export const toEnglish = join("english");
/** English text of the code → Polish. */
export const toPolish = join("polish");
