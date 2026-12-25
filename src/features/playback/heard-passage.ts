import type { Segment } from "@/types";

/** How many passages back one that is still being said is looked for. */
const BACK = 8;

export interface HeardPassage {
  /** Its place in the list, or -1 before anything was said. */
  index: number;
  /** When another passage may be the one, counted from the start of the meeting. */
  nextMs: number | null;
}

/**
 * The passage being said at a time: the one that began last and still lasts.
 * In a silence it is still the one that began last, so the mark does not blink.
 * The passages are in the order of their start.
 */
export function heardPassage(segments: Segment[], atMs: number): HeardPassage {
  let low = 0;
  let high = segments.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((segments[middle]?.startMs ?? 0) <= atMs) low = middle + 1;
    else high = middle;
  }
  const last = low - 1;
  const nextStart = segments[low]?.startMs ?? null;
  if (last < 0) return { index: -1, nextMs: nextStart };
  let index = last;
  for (let i = last; i >= Math.max(0, last - BACK); i--) {
    if ((segments[i]?.endMs ?? 0) > atMs) {
      index = i;
      break;
    }
  }
  const ends = segments[index]?.endMs ?? 0;
  const nextMs = ends > atMs && (nextStart === null || ends < nextStart) ? ends : nextStart;
  return { index, nextMs };
}
