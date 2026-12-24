import { type RefObject, useEffect, useRef, useState } from "react";

/** Marks where a part of a long screen begins. A part may have several marks. */
export const sectionMark = (id: string) => ({ "data-section": id });

/** Scrolling has ended when nothing moved for this long. */
const SETTLED_MS = 150;

/** Where a mark comes to rest, with the space its scroll margin asks for. */
const startOf = (mark: HTMLElement) =>
  mark.getBoundingClientRect().top - (parseFloat(getComputedStyle(mark).scrollMarginTop) || 0);

const marks = (body: HTMLElement) => [...body.querySelectorAll<HTMLElement>("[data-section]")];

/**
 * The last part that begins at or above the top of what is visible. At the very
 * end it is the last one, which may be too short to get there.
 */
function sectionInView(body: HTMLElement): string | undefined {
  const all = marks(body);
  const ended = body.scrollTop > 0 && body.scrollTop + body.clientHeight >= body.scrollHeight - 1;
  if (ended) return all.at(-1)?.dataset.section;
  const top = body.getBoundingClientRect().top + 1;
  const passed = all.filter((mark) => startOf(mark) <= top);
  return (passed.at(-1) ?? all[0])?.dataset.section;
}

/** Follows which part of a scrolling screen is in view, and goes to one. */
export function useSections<T extends string>(body: RefObject<HTMLElement | null>, first: T) {
  const [current, setCurrent] = useState<T>(first);
  // The last parts may be too short to reach the top, so a part that was
  // chosen stays marked until the person scrolls again.
  const going = useRef(false);

  useEffect(() => {
    const element = body.current;
    if (!element) return;
    let settled: ReturnType<typeof setTimeout> | undefined;
    const follow = () => {
      clearTimeout(settled);
      settled = setTimeout(() => (going.current = false), SETTLED_MS);
      const section = sectionInView(element);
      if (!going.current && section) setCurrent(section as T);
    };
    element.addEventListener("scroll", follow, { passive: true });
    return () => {
      clearTimeout(settled);
      element.removeEventListener("scroll", follow);
    };
  }, [body]);

  const goTo = (section: T) => {
    const element = body.current;
    if (!element) return;
    const all = marks(element);
    const mark = all.find((m) => m.dataset.section === section);
    if (!mark) return;
    const distance = startOf(mark) - element.getBoundingClientRect().top;
    // The first part starts with whatever is above its mark.
    const top = mark === all[0] ? 0 : element.scrollTop + distance;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const furthest = element.scrollHeight - element.clientHeight;
    going.current = Math.abs(Math.min(top, furthest) - element.scrollTop) > 1;
    setCurrent(section);
    element.scrollTo({ top, behavior: still ? "auto" : "smooth" });
  };

  return { current, goTo };
}
