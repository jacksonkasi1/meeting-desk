import type { AssistantSelection } from "@/types";

export interface Selected {
  range: Range;
  /** The value of `data-ask` where it is. */
  part: string;
  selection: AssistantSelection;
}

const NOT_HERE = 'input, textarea, [contenteditable="true"], [role="dialog"], [role="alertdialog"]';

const elementOf = (node: Node): Element | null =>
  node instanceof Element ? node : node.parentElement;

/** The words of the range that are inside the element. */
function wordsWithin(range: Range, element: Element): string {
  const own = document.createRange();
  own.selectNodeContents(element);
  if (!range.intersectsNode(element)) return "";
  if (range.compareBoundaryPoints(Range.START_TO_START, own) > 0) {
    own.setStart(range.startContainer, range.startOffset);
  }
  if (range.compareBoundaryPoints(Range.END_TO_END, own) < 0) {
    own.setEnd(range.endContainer, range.endOffset);
  }
  return own.toString().trim();
}

/** Text selected inside one part marked `data-ask`, with the passages it is in. */
export function readSelection(): Selected | null {
  const chosen = document.getSelection();
  if (!chosen || chosen.isCollapsed || chosen.rangeCount === 0) return null;
  const range = chosen.getRangeAt(0);
  const start = elementOf(range.startContainer);
  const root = start?.closest<HTMLElement>("[data-ask]");
  if (!root || start?.closest(NOT_HERE)) return null;
  // Three clicks select a paragraph up to the very start of what follows it.
  const endsHere = root.contains(range.endContainer) || range.endOffset === 0;
  const text = chosen.toString().trim();
  if (!endsHere || !text) return null;
  const segmentIds = [...root.querySelectorAll<HTMLElement>("[data-segment-id]")]
    .filter((passage) => wordsWithin(range, passage) !== "")
    .flatMap(({ dataset }) => dataset.segmentId ?? []);
  return { range, part: root.dataset.ask ?? "", selection: { text, segmentIds } };
}
