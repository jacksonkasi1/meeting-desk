import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type ShownVersion, useShownVersion } from "@/stores/shown-version";
import type { TextKey } from "@/stores/texts";

function scrollerOf(element: HTMLElement | null): HTMLElement | null {
  const up = element?.parentElement ?? null;
  return !up || /auto|scroll/.test(getComputedStyle(up).overflowY) ? up : scrollerOf(up);
}

const isOf = (key: TextKey, { shown, over }: ReturnType<typeof useShownVersion.getState>) =>
  !over && shown?.key === key ? shown : null;

interface VersionOnPage {
  /** What the page shows in place of its text. */
  version: ShownVersion | null;
  /** The text is back after that. */
  returned: boolean;
}

/** The earlier version that is read on the page of a text, which then returns to where it was scrolled to. */
export function useVersionPage(key: TextKey, page: RefObject<HTMLElement | null>): VersionOnPage {
  const version = useShownVersion((s) => isOf(key, s));
  const [left, setLeft] = useState(false);
  if (version && !left) setLeft(true);
  const place = useRef(0);
  useEffect(
    () =>
      // Before anything is drawn: a shorter text would lose the place.
      useShownVersion.subscribe((now, before) => {
        if (isOf(key, now) && !isOf(key, before)) place.current = scrollerOf(page.current)?.scrollTop ?? 0;
      }),
    [key, page],
  );
  const id = version?.id;
  useLayoutEffect(() => {
    if (left) scrollerOf(page.current)?.scrollTo({ top: id === undefined ? place.current : 0 });
  }, [id, left, page]);
  return { version, returned: left && !version };
}
