import { type RefObject, useEffect, useEffectEvent, useState } from "react";
import { returnTo } from "@/features/transcript/talk-place";

export interface LiveTarget {
  startMs?: number;
}

/** Long enough to find it with the eyes after the page has moved. */
const MARKED_MS = 2200;
/** What stays in view above the place. */
const ABOVE = 48;

/** Goes to the time a source names, and says for a moment which time that is. */
export function useLiveTarget(
  target: LiveTarget | null,
  scroller: RefObject<HTMLDivElement | null>,
  leave: () => void,
  /** Draws the words of that time, if they are not drawn. */
  show?: (atMs: number) => void,
): number | null {
  const [marked, setMarked] = useState<number | null>(null);
  const [followed, setFollowed] = useState<LiveTarget | null>(null);
  const atMs = target?.startMs ?? null;
  if (target !== followed) {
    setFollowed(target);
    setMarked(atMs);
  }

  const reveal = useEffectEvent(() => {
    if (!scroller.current || atMs === null) return;
    leave();
    show?.(atMs);
    returnTo(scroller.current, { atMs, offset: ABOVE });
  });
  useEffect(() => {
    if (atMs === null) return;
    // After the words have a size again, if another tab was showing.
    const frame = requestAnimationFrame(reveal);
    const timer = setTimeout(() => setMarked(null), MARKED_MS);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
    };
  }, [target, atMs]);
  return marked;
}
