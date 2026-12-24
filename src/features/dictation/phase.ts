import type { DictationStatus } from "@/types";

/** From the press until the last word is read. */
export const isDictating = ({ phase }: DictationStatus): boolean =>
  phase === "starting" || phase === "listening" || phase === "finishing";

/** For who cannot see it. */
export const PHASE_NAME: Record<DictationStatus["phase"], string> = {
  idle: "",
  starting: "Starting",
  listening: "Listening",
  finishing: "Finishing",
  done: "Done",
  card: "",
  failed: "",
};
