/** The file with instructions that the user takes to an MCP client, in the language of the window. */
import { language } from "../../../shared/i18n/index.svelte";
import type { ClientAccess } from "../clientFiles";
import { english } from "./english";
import { polish } from "./polish";

export const instruction = (a: ClientAccess): string => (language.current === "en" ? english(a) : polish(a));
