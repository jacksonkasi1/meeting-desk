import { type RefObject, useEffect, useRef } from "react";

/** Nothing in particular has the keyboard. */
export const isPageFocus = (): boolean =>
  document.activeElement === document.body || !!document.activeElement?.matches("main");

/**
 * Opening another page removes what had the keyboard. The new page gets it, so
 * that Tab goes on from there and not from the start of the window.
 */
export function usePageFocus(page: string): RefObject<HTMLElement | null> {
  const main = useRef<HTMLElement>(null);
  const shown = useRef(page);
  useEffect(() => {
    if (shown.current === page) return;
    shown.current = page;
    if (isPageFocus()) main.current?.focus({ preventScroll: true });
  }, [page]);
  return main;
}
