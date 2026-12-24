import { type RefObject, useEffect, useEffectEvent, useState } from "react";
import type { SegmentFilter } from "./use-segments";
import type { MeetingTarget } from "./use-view";
import type { SegmentListHandle } from "./use-virtual-rows";

/** Long enough to find it with the eyes after the page has moved. */
const MARKED_MS = 2200;

/** Goes to the passage a link points to and marks it for a moment. */
export function useTargetPassage(
  target: MeetingTarget | null,
  filter: SegmentFilter,
  list: RefObject<SegmentListHandle | null>,
): string | null {
  const [marked, setMarked] = useState<string | null>(null);
  const [followed, setFollowed] = useState<MeetingTarget | null>(null);
  const { visible, reset } = filter;
  const id = target?.segmentId ?? null;
  if (target !== followed) {
    setFollowed(target);
    setMarked(id);
    // A filter may be hiding it.
    if (id && !visible.some((s) => s.id === id)) reset();
  }

  const reveal = useEffectEvent(() => {
    const index = visible.findIndex((s) => s.id === id);
    if (index >= 0) list.current?.reveal(index);
  });
  useEffect(() => {
    if (!id) return;
    // After the list has a size again, if another part was showing.
    const frame = requestAnimationFrame(reveal);
    const timer = setTimeout(() => setMarked(null), MARKED_MS);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
    };
  }, [target, id]);
  return marked;
}
