import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

/** Within this distance of the end, the reader is still following. */
const NEAR = 32;

interface Follow {
  ref: RefObject<HTMLDivElement | null>;
  /** True after the reader scrolled up, which stops the following. */
  away: boolean;
  onScroll: () => void;
  jump: () => void;
}

/** Keeps the end of a growing list in view until the reader scrolls up. */
export function useFollow(content: unknown): Follow {
  const ref = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const [away, setAway] = useState(false);

  const toEnd = useCallback(() => {
    const element = ref.current;
    if (element && following.current) element.scrollTop = element.scrollHeight;
  }, []);

  useLayoutEffect(toEnd, [content, toEnd]);

  useEffect(() => {
    if (!ref.current) return;
    const resize = new ResizeObserver(toEnd);
    resize.observe(ref.current);
    return () => resize.disconnect();
  }, [toEnd]);

  const onScroll = () => {
    const element = ref.current;
    if (!element) return;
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

  return { ref, away, onScroll, jump };
}
