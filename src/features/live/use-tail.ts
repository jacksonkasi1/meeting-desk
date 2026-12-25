import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { scrollerOf, STEP } from "@/hooks/use-steps";

/** While the newest is followed, no more than this is drawn. */
const MOST = 2 * STEP;
/** How far before the first one drawn the earlier ones are added. */
const AHEAD = "1200px";

const selecting = (): boolean => document.getSelection()?.isCollapsed === false;

export interface Tail {
  /** The first one that is drawn. */
  from: number;
  /** The `ref` of an empty element before the first one drawn. Always there. */
  start: (node: HTMLElement | null) => void;
  /** Draws everything from this one on. */
  showFrom: (index: number) => void;
}

/**
 * Draws the end of a list that grows for hours: the newest ones while they are
 * followed, and earlier ones when somebody scrolls up to them. What is on the
 * screen stays where it is when earlier ones are added, by the height they
 * add: WebKit does not do that by itself.
 */
export function useTail(total: number, away: boolean): Tail {
  // Without a way to see the start coming, everything is drawn.
  const [whole] = useState(() => typeof IntersectionObserver === "undefined");
  const [from, setFrom] = useState(0);
  const [node, start] = useState<HTMLElement | null>(null);
  /** Height and position before earlier ones are added. */
  const before = useRef<{ height: number; top: number } | null>(null);

  // Another recording, with fewer words than were left out of the one before.
  if (from > total) setFrom(0);
  // Nobody sees the start while the end is followed, so it can go. Not under a selection, which may reach there.
  if (!whole && !away && total - from > MOST && !selecting()) setFrom(total - STEP);

  const showFrom = useCallback(
    (index: number) => {
      if (index >= from) return;
      const element = node && scrollerOf(node);
      if (element) before.current = { height: element.scrollHeight, top: element.scrollTop };
      setFrom(Math.max(0, index));
    },
    [node, from],
  );

  useLayoutEffect(() => {
    const element = node && scrollerOf(node);
    const was = before.current;
    before.current = null;
    if (element && was) void element.scrollTo({ top: was.top + element.scrollHeight - was.height });
  }, [from, node]);

  useEffect(() => {
    // Only for a reader: what follows the end would add and remove them in turns.
    if (!node || !away || from === 0) return;
    // A new observer for each step: it reports at once if the start is still near.
    const observer = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && showFrom(from - STEP),
      { root: scrollerOf(node), rootMargin: `${AHEAD} 0px` },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [node, away, from, showFrom]);

  return { from: Math.min(from, total), start, showFrom };
}
