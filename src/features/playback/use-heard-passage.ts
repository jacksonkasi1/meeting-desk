import { useCallback } from "react";
import type { Segment } from "@/types";
import { heardPassage } from "./heard-passage";
import { usePlayer } from "./player";
import { useHeard } from "./use-heard";

/** The passage that is being heard, or null before anything was played. */
export function useHeardPassage(segments: Segment[]): string | null {
  const read = useCallback(
    (positionMs: number) => {
      const { passageId } = usePlayer.getState();
      // One passage on its own is the one, whatever else was said meanwhile.
      if (passageId) return { value: passageId, nextMs: null };
      const { index, nextMs } = heardPassage(segments, positionMs);
      return { value: segments[index]?.id ?? null, nextMs };
    },
    [segments],
  );
  return useHeard(read, null);
}
