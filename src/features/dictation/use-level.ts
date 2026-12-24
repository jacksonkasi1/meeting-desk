import { useEffect, useState } from "react";
import { onFloat } from "@/services/float";

/** How much of the level each bar shows, so that they look like a voice and not like a block. */
const SHARES = [0.4, 0.7, 0.5, 0.85, 1, 0.75, 0.9, 0.55, 0.35];
const MIDDLE = (SHARES.length - 1) / 2;
/** Of the level before, as in Handy. */
const SMOOTH = 0.7;
const QUIET = SHARES.map(() => 0);

/** A bar never vanishes: 3 of 18 px. */
const height = (level: number) => Math.min(100, 17 + level ** SMOOTH * 83);

/**
 * How tall the bars are, in percent. The one level that is measured shows in
 * the middle and runs outwards: a bar further out shows an earlier one.
 */
export function useLevel(): number[] {
  const [bars, setBars] = useState(QUIET);
  useEffect(() => {
    let recent: number[] = [];
    return onFloat("dictation-level", (level) => {
      const now = (recent[0] ?? 0) * SMOOTH + Math.min(1, Math.max(0, level)) * (1 - SMOOTH);
      recent = [now, ...recent].slice(0, MIDDLE + 1);
      setBars(SHARES.map((share, i) => share * (recent[Math.abs(i - MIDDLE)] ?? 0)));
    });
  }, []);
  return bars.map(height);
}
