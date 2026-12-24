import { type RefObject, useEffect, useEffectEvent } from "react";
import type { Segment } from "@/types";
import type { TalkPlace } from "./talk-place";
import type { SegmentListHandle } from "./use-virtual-rows";

/** When the final transcript takes the place of the draft, it shows the same moment. */
export function useReturnToPlace(
  place: RefObject<TalkPlace | null>,
  segments: Segment[],
  list: RefObject<SegmentListHandle | null>,
): void {
  const go = useEffectEvent(() => {
    const at = place.current;
    const index = at ? segments.findLastIndex(({ startMs }) => startMs <= at.atMs) : -1;
    if (index > 0) list.current?.reveal(index, "start");
  });
  useEffect(() => go(), []);
}
