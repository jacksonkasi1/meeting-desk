import type { Virtualizer } from "@tanstack/react-virtual";
import { type RefObject, useEffect, useRef } from "react";
import { type Away, awayFrom, isComfortable, type Span } from "@/features/playback/follow";
import { useLatest } from "@/hooks/use-latest";

/** A scroll this soon after a wheel, key or touch is the person's own. */
const THEIRS_MS = 1000;
const SCROLL_KEYS = ["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"];

interface FollowOptions {
  scroller: RefObject<HTMLDivElement | null>;
  virtualizer: Virtualizer<HTMLDivElement, Element>;
  /** The place of the passage being heard, or -1. */
  heardIndex: number;
  onAway: (away: Away) => void;
}

/** Where a row and the list around it are on the screen. */
function spansOf(list: HTMLElement, index: number): { row: Span | null; view: Span } {
  const row = list.querySelector(`[data-index="${index}"]`);
  return { row: row?.getBoundingClientRect() ?? null, view: list.getBoundingClientRect() };
}

/**
 * Keeps the passage being heard where it can be read, until a person scrolls
 * it out of sight. Then the list is theirs, and `onAway` says which way the
 * passage lies. Returns how to follow again.
 */
export function useFollowHeard({ scroller, virtualizer, heardIndex, onAway }: FollowOptions): () => void {
  const following = useRef(true);
  const theirs = useRef(0);

  const keep = useLatest(() => {
    const list = scroller.current;
    if (!list || heardIndex < 0 || !following.current) return;
    const { row, view } = spansOf(list, heardIndex);
    if (!isComfortable(row, view)) virtualizer.scrollToIndex(heardIndex, { align: "center" });
  });
  const tell = useLatest(onAway);
  useEffect(() => {
    // Nothing is away when nothing is heard.
    if (heardIndex < 0) tell(null);
    else keep();
  }, [heardIndex, keep, tell]);

  // A window that became smaller can leave the passage under the player.
  useEffect(() => {
    const list = scroller.current;
    if (!list || typeof ResizeObserver === "undefined") return;
    const watcher = new ResizeObserver(() => keep());
    watcher.observe(list);
    return () => watcher.disconnect();
  }, [scroller, keep]);

  const scrolled = useLatest(() => {
    const list = scroller.current;
    if (!list || heardIndex < 0 || performance.now() - theirs.current > THEIRS_MS) return;
    const { row, view } = spansOf(list, heardIndex);
    const away = awayFrom(row, view, heardIndex, virtualizer.range?.startIndex ?? 0);
    following.current = away === null;
    onAway(away);
  });
  useEffect(() => {
    const list = scroller.current;
    if (!list) return;
    const mark = () => {
      theirs.current = performance.now();
    };
    const onKey = (event: KeyboardEvent) => {
      if (SCROLL_KEYS.includes(event.key)) mark();
    };
    list.addEventListener("wheel", mark, { passive: true });
    list.addEventListener("touchmove", mark, { passive: true });
    list.addEventListener("pointerdown", mark);
    list.addEventListener("keydown", onKey);
    list.addEventListener("scroll", scrolled, { passive: true });
    return () => {
      list.removeEventListener("wheel", mark);
      list.removeEventListener("touchmove", mark);
      list.removeEventListener("pointerdown", mark);
      list.removeEventListener("keydown", onKey);
      list.removeEventListener("scroll", scrolled);
    };
  }, [scroller, scrolled]);

  return useLatest(() => {
    following.current = true;
    theirs.current = 0;
    onAway(null);
    // After the list has drawn the passage the sound was moved to.
    requestAnimationFrame(keep);
  });
}
