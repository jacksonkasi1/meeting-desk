import { useCallback, useEffect, useState } from "react";

/** More than fits on the tallest screen, and drawn before anybody waits. */
export const STEP = 60;
/** How far before the end of what is drawn the next rows are added. */
const AHEAD = "1200px";

/** What scrolls `node`, so that "near" is measured inside of it. */
export function scrollerOf(node: HTMLElement): HTMLElement | null {
  for (let parent = node.parentElement; parent; parent = parent.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(parent).overflowY)) return parent;
  }
  return null;
}

export interface Steps {
  /** How many rows to draw. */
  count: number;
  /** Whether rows are left to draw. */
  more: boolean;
  /** The `ref` of an empty element after the last row drawn, while there are more. */
  end: (node: HTMLElement | null) => void;
  /** Draws every row, for a key that goes to the last one. */
  all: () => void;
}

/**
 * Draws a long list in steps: the first rows at once, the next ones when its
 * end comes near. A list of thousands opens as quickly as a short one, and
 * what nobody scrolls to takes no memory. `atLeast` rows are drawn at once.
 */
export function useSteps(total: number, atLeast = 0): Steps {
  // Without a way to see the end coming, everything is drawn.
  const [count, setCount] = useState(() =>
    typeof IntersectionObserver === "undefined" ? Infinity : atLeast + STEP,
  );
  const [node, end] = useState<HTMLElement | null>(null);
  const more = count < total;

  useEffect(() => {
    if (!node || !more) return;
    // A new observer for each step: it reports at once if the end is still near.
    const observer = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setCount((now) => now + STEP),
      { root: scrollerOf(node), rootMargin: `${AHEAD} 0px` },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [node, count, more]);

  const all = useCallback(() => setCount(Infinity), []);
  return { count: Math.min(count, total), more, end, all };
}
