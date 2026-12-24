/** What is at the top of a talk while it is being read, and how far above the edge it begins. */
export interface TalkPlace {
  atMs: number;
  offset: number;
}

/** On every block of a talk, with the time it began. */
const BLOCK = "[data-start-ms]";

const blocksOf = (scroller: HTMLElement) => scroller.querySelectorAll<HTMLElement>(BLOCK);
const topOf = (element: HTMLElement) => element.getBoundingClientRect().top;

/** The first block that is in view. Blocks are in order, so few are measured. */
export function readPlace(scroller: HTMLElement): TalkPlace | null {
  const blocks = blocksOf(scroller);
  const edge = topOf(scroller);
  let low = 0;
  let high = blocks.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    const block = blocks[middle];
    if (block && block.getBoundingClientRect().bottom <= edge) low = middle + 1;
    else high = middle;
  }
  const first = blocks[low];
  return first ? { atMs: Number(first.dataset.startMs), offset: topOf(first) - edge } : null;
}

/** Puts the same words at the same height again. */
export function returnTo(scroller: HTMLElement, { atMs, offset }: TalkPlace): void {
  const block = [...blocksOf(scroller)].findLast((b) => Number(b.dataset.startMs) <= atMs);
  if (block) scroller.scrollTop += topOf(block) - topOf(scroller) - offset;
}
