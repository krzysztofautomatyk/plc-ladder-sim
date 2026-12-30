/** The progress in the exercises, as the workspace file has it. */
import type { ExerciseProgress } from "../types";

/** Takes only what has the right form: the file can come from another computer. */
export function parseProgress(raw: unknown): ExerciseProgress {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return {};
  return Object.fromEntries(
    Object.entries(raw as Record<string, unknown>).flatMap(([id, one]) => {
      const { tries, done } = (one ?? {}) as { tries?: unknown; done?: unknown };
      if (typeof tries !== "number" || !Number.isInteger(tries) || tries < 0) return [];
      return [[id, { tries, ...(typeof done === "string" && !Number.isNaN(Date.parse(done)) ? { done } : {}) }]];
    }),
  );
}
