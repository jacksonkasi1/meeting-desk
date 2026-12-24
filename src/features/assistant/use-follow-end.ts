import { useEffect, useLayoutEffect, useRef, useState } from "react";

/** Close enough to the end to count as being there. */
const NEAR = 32;

/** The message at the top of the view, and how much of it is above. */
interface Anchor {
  message: HTMLElement;
  above: number;
}

function anchorIn(box: HTMLElement): Anchor | null {
  const top = box.getBoundingClientRect().top;
  for (const message of box.querySelectorAll<HTMLElement>("[data-message]")) {
    const { bottom, height, top: start } = message.getBoundingClientRect();
    if (bottom > top && height > 0) return { message, above: (top - start) / height };
  }
  return null;
}

/**
 * Keeps the end in view while text is added, unless a person scrolled up. When
 * the width changes, what they were reading stays where it was. `newest`
 * changes when something is asked, which always shows the end.
 */
export function useFollowEnd(newest: string | undefined) {
  const box = useRef<HTMLDivElement>(null);
  const [atEnd, setAtEnd] = useState(true);
  const following = useRef(true);
  const anchor = useRef<Anchor | null>(null);
  const width = useRef(0);

  const follow = (value: boolean) => {
    following.current = value;
    setAtEnd(value);
  };

  const toEnd = () => {
    follow(true);
    box.current?.scrollTo({ top: box.current.scrollHeight });
  };

  const onScroll = () => {
    const element = box.current;
    // A scroll caused by a new width says nothing about what a person wants.
    if (!element || element.clientWidth !== width.current) return;
    follow(element.scrollHeight - element.scrollTop - element.clientHeight < NEAR);
    anchor.current = following.current ? null : anchorIn(element);
  };

  useLayoutEffect(() => {
    following.current = true;
    const element = box.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [newest]);

  useEffect(() => {
    const element = box.current;
    if (!element) return;
    width.current = element.clientWidth;
    const observer = new ResizeObserver(() => {
      const resized = element.clientWidth !== width.current;
      width.current = element.clientWidth;
      if (following.current) element.scrollTop = element.scrollHeight;
      else if (resized && anchor.current) {
        const { message, above } = anchor.current;
        const at = message.getBoundingClientRect();
        element.scrollTop += at.top + above * at.height - element.getBoundingClientRect().top;
      }
    });
    observer.observe(element);
    if (element.firstElementChild) observer.observe(element.firstElementChild);
    return () => observer.disconnect();
  }, []);

  return { box, atEnd, onScroll, toEnd };
}
