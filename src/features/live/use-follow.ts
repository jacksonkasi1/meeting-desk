import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

/** Within this distance of the end, the reader is still following. */
const NEAR = 32;

const sizeOf = (element: HTMLElement) => `${element.clientWidth}x${element.clientHeight}`;

/** Words that move away cannot be selected. */
function isSelecting(element: HTMLElement): boolean {
  const selection = document.getSelection();
  return !!selection && !selection.isCollapsed && element.contains(selection.anchorNode);
}

interface Follow {
  ref: RefObject<HTMLDivElement | null>;
  /** True after the reader scrolled up, which stops the following. */
  away: boolean;
  onScroll: () => void;
  jump: () => void;
  /** Stops following, to show another place. */
  leave: () => void;
}

/** Keeps the end of a growing list in view until the reader scrolls up. */
export function useFollow(content: unknown): Follow {
  const ref = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const [away, setAway] = useState(false);
  const size = useRef("");

  const toEnd = useCallback(() => {
    const element = ref.current;
    if (element && following.current && !isSelecting(element)) element.scrollTop = element.scrollHeight;
  }, []);

  useLayoutEffect(toEnd, [content, toEnd]);

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const resize = new ResizeObserver(() => {
      size.current = sizeOf(element);
      toEnd();
    });
    resize.observe(element);
    // The words take more or fewer lines when the width changes.
    if (element.firstElementChild) resize.observe(element.firstElementChild);
    return () => resize.disconnect();
  }, [toEnd]);

  const onScroll = () => {
    const element = ref.current;
    if (!element) return;
    // A scroll caused by a new size says nothing about what the reader wants.
    if (size.current && size.current !== sizeOf(element)) return;
    const near = element.scrollHeight - element.scrollTop - element.clientHeight < NEAR;
    following.current = near;
    setAway(!near);
  };

  const jump = () => {
    following.current = true;
    setAway(false);
    toEnd();
    ref.current?.focus({ preventScroll: true });
  };

  const leave = () => {
    following.current = false;
    setAway(true);
  };

  return { ref, away, onScroll, jump, leave };
}
