/** Top and bottom of something on the screen. */
export interface Span {
  top: number;
  bottom: number;
}

/** The share of the list, from its lower edge, that the player lies over or near. */
const BELOW = 0.25;
const ABOVE = 8;

/**
 * Whether the passage being heard is where it can be read with ease: all of
 * it in the list, clear of the player. One taller than that room counts when
 * its start is there.
 */
export function isComfortable(row: Span | null, view: Span): boolean {
  if (!row) return false;
  const floor = view.bottom - (view.bottom - view.top) * BELOW;
  const roomy = row.bottom - row.top <= floor - view.top - ABOVE;
  return row.top >= view.top + ABOVE && (roomy ? row.bottom <= floor : row.top < floor);
}

/** Whether any of it shows, which is all it takes to go on following after a scroll by hand. */
export function isInView(row: Span | null, view: Span): boolean {
  return !!row && row.bottom > view.top && row.top < view.bottom;
}

export type Away = "up" | "down" | null;

/** Which way the passage being heard lies when it is out of sight. */
export function awayFrom(row: Span | null, view: Span, heardIndex: number, firstShown: number): Away {
  if (isInView(row, view)) return null;
  if (row) return row.top < view.top ? "up" : "down";
  return heardIndex < firstShown ? "up" : "down";
}
