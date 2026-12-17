import { backend } from "./backend";
import { dns } from "./dns";
import { measure } from "./measure";
import { shell } from "./shell";

/** Turkish, keyed by the English text it replaces. */
export const tr: Record<string, string> = { ...backend, ...shell, ...measure, ...dns };
